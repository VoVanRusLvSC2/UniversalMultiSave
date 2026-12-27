"""Comments cannot authorize a worker to run before its panel exists."""
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from check_panel_owners import verify_panels
from ums_scenario.frontend.recovery_ast import panel_stamps
from ums_scenario.compiler.frames import frame_io

key = '"UMS47.Sequence."+IntToString(gv_panel)'
writer = 'bool UMSW_Run2(){ DataTableSetInt(true,'+key+',uwEpoch); return true; }'
reader = 'bool UMSW_Run1(){ DataTableGetInt(true,'+key+'); return true; }'
fake = 'bool UMSW_Run3(){ // Restore literal panel owner DataTableSetInt(true,'+key+',uwEpoch);\n return true; }'
assert panel_stamps(fake) == [[], []]
assert panel_stamps(writer.replace("uwEpoch", "0")) == [[], []]
assert panel_stamps(writer) == [["gv_panel"], []]
workers = {1:reader, 2:writer, 3:fake}
code = frame_io({i:(f"gt_Test{i}",body,1,{}) for i,body in workers.items()}, [])
launch = code.split("bool UMSW_Launch(",1)[1].split("\n}",1)[0]
verify_panels(workers, [launch])
for group, runs in [
    ({1:reader,3:fake},[launch]),
    (workers,[launch,launch]),
    (workers,[launch.replace("uwOwner[i]==2","uwOwner[i]==3")]),
    (workers,[launch.replace("i=1;", "i=2;")]),
]:
    try:
        verify_panels(group, runs)
    except ValueError:
        continue
    raise AssertionError("Invalid panel schedule accepted")
print("PASS panel ownership from AST, missing producer and wrong launch order rejected")

from check_panel_owners import verify_parent_bindings

panel = """bool UMSW_Run2(){
    int uwSequenceOwner48;
    if (uwSlot>0) {
        uwSequenceOwner48=gv_panel;
        DataTableSetInt(true,"UMS47.Sequence."+IntToString(gv_panel),uwEpoch);
    }
    else {
        gv_panel=UMSL47_DialogLastCreated();
        uwSequenceOwner48=gv_panel;
    }
    UMSX_libNtve_gf_CreateDialogItemImage(uwSequenceOwner48, 1);
    return true;
}"""
verify_parent_bindings(panel, ["gv_panel"])
for bad in (panel.replace("=gv_panel;", "=gv_other;", 1),
            panel.replace("UMSL47_DialogLastCreated();", "UMSL47_DialogLastCreated(); F();"),
            panel.replace("UMSX_libNtve_gf_CreateDialogItemImage", "Publish")):
    try:
        verify_parent_bindings(bad, ["gv_panel"])
    except ValueError:
        continue
    raise AssertionError("invalid pinned parent accepted")
print("PASS original and replayed parent agree, capture is adjacent and cannot escape")

from ums_scenario.presentation import binding_key
key = binding_key("gv_panel", "Dialog")
claim = f'gv_panel=UMSL47_Claim("{key}",false,UMSL47_DialogLastCreated());'
claimed = panel.replace("gv_panel=UMSL47_DialogLastCreated();", claim).replace(
    "if (uwSlot>0) {", "if (uwSlot>0) { " + claim)
verify_parent_bindings(claimed, ["gv_panel"])
for bad in (claimed.replace(key, "wrong", 1), claimed.replace(",false,", ",true,"),
            claimed.replace(claim, "", 1), claimed.replace(claim, claim+" Publish();")):
    try:
        verify_parent_bindings(bad, ["gv_panel"])
    except ValueError:
        continue
    raise AssertionError("incorrect owner claim accepted")
print("PASS original and resumed panel claims match the expected dialog key and kind")

from check_panel_owners import verify_item_bindings
phase = """
    UMSX_libNtve_gf_CreateDialogItemLabel(gv_panel,100);
    uwSequenceItem50=DialogControlLastCreated();
    UMSX_Fade(uwSequenceItem50,PlayerGroupAll(),1.0,0.0);
"""
seq = ("bool Run(){int uwSequenceItem50; if (uwPc>0) {" + phase +
       "DataTableSetInt(true," + '"UMS47.Sequence."+IntToString(gv_panel),uwEpoch);}' +
       phase.replace("gv_panel","uwSequenceOwner48") + "return true;}")
verify_item_bindings(seq,["gv_panel"])
for bad in (seq.replace("100","110",1), seq.replace("1.0","0.1",1),
            seq.replace("DialogControlLastCreated()", "Old()",1),
            seq.replace("Label(gv_panel,100);", "Label(gv_panel,100); Other();",1),
            seq.replace("Fade(uwSequenceItem50,", "Fade(DialogControlLastCreated(),",1)):
    try:
        verify_item_bindings(bad,["gv_panel"])
    except ValueError:
        continue
    raise AssertionError("Unmatched control accepted")
print("PASS matching producer and delayed setter on both execution paths")
