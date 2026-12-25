"""Independent windows sharing an array with multi-writer, live-only siblings."""
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import binding_key
from ums_scenario.verification.widget_claims import verify_guarded_transfers, verify_observed_claims
from ums_scenario.verification.vacant_slots import verify_vacant_slots
from widget_vm48 import widget_vm, install

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_scalar_widgets import scalar_widgets, verify_scalar_widgets, verify_widget_preflight

sample="""
const int SIZE=3;
int[SIZE + 1] gv_windows;
int[3] gv_icons;
int gv_title;
void Settings(){
    DialogCreate(500,400,c_anchorCenter,0,0,true);
    gv_windows[1]=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),30,30,c_anchorTopLeft,0,0,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_icons[2]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),80,30,c_anchorTopLeft,0,0,StringToText(""),"b.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_title=DialogControlLastCreated();
}
void Other(){
    DialogCreate(40,40,c_anchorCenter,0,0,true);
    gv_windows[3]=DialogLastCreated();
}
void Replace(){
    DialogDestroy(gv_windows[3]);
    DialogCreate(100,100,c_anchorCenter,0,0,true);
    gv_windows[3]=DialogLastCreated();
}
void CloseSettings(){DialogDestroy(gv_windows[1]);}
"""


def prepare(source):
    files={"ui":source}
    state=scan_scripts(ET.fromstring("<TriggerData/>"),"",files)
    return state,files["ui"]


state,hud=prepare(sample)
assert state.observed_cells=={"gv_windows[3]"}, state.scalar_widgets
code,report=generate("",[],[],expanded=True,scripts=state)
verify_worker(code)
rows=report.splitlines()
fields=scalar_widgets(rows)
assert len(fields)==3,fields
stream=list(tokens(code))
ends=pairs(stream)
verify_scalar_widgets(stream,ends,fields,rows)
assert verify_widget_preflight(stream,ends,rows,fields)==3
assert verify_observed_claims([hud],rows)==1
assert verify_guarded_transfers(stream,rows)==1
assert verify_vacant_slots(stream,rows)==2
for tag in ("DirectClaim48","ObservedCell48","ScalarWidgetFactory"):
    try:
        verify_vacant_slots(stream,[r for r in rows if not r.startswith(tag+"\t")])
    except ValueError:
        pass
    else:
        raise AssertionError(f"missing {tag} accepted as an empty slot")
for phase in ("true","false"):
    damaged=code.replace("UMSL47_Widget(k,gv_windows[3],false,"+phase,
                         "UMSL47_Widget(k,gv_windows[1],false,"+phase)
    try:
        verify_guarded_transfers(list(tokens(damaged)),rows)
    except ValueError as exc:
        assert "Invalid guarded transfer" in str(exc)
    else:
        raise AssertionError("incorrect sibling transfer accepted")
key=binding_key("gv_windows[3]","Dialog")
assert hud.count(f'UMSL47_Claim("{key}",false,')==2
assert "i0!=1 && i0!=3" in code
assert "DirectClaim48\tDialog\tgv_windows[3]" in report
assert "ObservedCell48\tDialog\tgv_windows[3]\t2" in report
for changed in [hud.replace(f'UMSL47_Claim("{key}",false,','Other(',1),hud+hud]:
    try:
        verify_observed_claims([changed],rows)
    except ValueError as exc:
        assert 'cell claim' in str(exc)
    else:
        raise AssertionError("incorrect number of assignments accepted")
assert "ScalarWidgetFactory\tDialog\tgv_windows[3]" not in report
try:
    verify_observed_claims([hud.replace("gv_windows[3]=","gv_windows[1]=")],rows)
except ValueError:
    pass
else:
    raise AssertionError("claim for another cell accepted")
for bad in ("GetSlot()","4","SIZE"):
    assert not prepare(sample.replace("gv_windows[3]=",f"gv_windows[{bad}]=",1))[0].scalar_widgets
print("PASS constant bounds, scalar and indexed children, repeated sibling and stamped assignment verification")

vm=widget_vm(code)
vm.eval("let gv_windows=[0,0,0,0],gv_icons=[0,0,0],gv_title=0;")
install(vm,hud[:hud.index("const int SIZE")]+hud[hud.index("void Settings"):])
install(vm,Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(vm,code[code.index("void UMSX_Scalar"):code.index("void UMSL47_ForgetControl")])
install(vm,code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install(vm,code[code.index("void UMS_AutoPrepareFields"):code.index("void UMS_BindScenario")])
vm.eval("""
Settings(); Other(); Replace();
const peer=gv_windows[3];
UMS_AutoSave();
for(let i=0;i<100;i++){
 if(i%3===0)CloseSettings();
 else UMSL47_DialogControlDestroy(i%3===1?gv_icons[2]:gv_title);
 UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(engine.size!==2||!engine.has(peer)||gv_windows[3]!==peer)throw Error("wrong window");
 if(pictures.size!==2||pictures.get(gv_icons[2])!==gv_windows[1]||pictures.get(gv_title)!==gv_windows[1])
    throw Error("wrong child");
 if(errors.length)throw Error(JSON.stringify(errors));
}
""")
print("PASS 100 repairs preserve the other active window and reconstruct individual children")
