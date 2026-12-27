"""Exercise stock group-wide list selection with per-seat readback."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate
from ums_scenario.verification.registered_controls import verify as verify_registered
from ums_scenario.frontend.recovery_ast import index


def bind(field, prefix):
    return f"""
    group=PlayerGroupAll();
    seat=-1;
    while(true) {{
        seat=PlayerGroupNextPlayer(group,seat);
        if(seat<0) {{ break; }}
        {field}[seat]=Dialog{prefix}LastCreated();
    }}
"""


source = """int[17] gv_box;
int[17] gv_host;
trigger gt_make;
bool Build(bool cond,bool run) {
    playergroup group;
    int seat;
    DialogCreate(500,400,c_anchorCenter,-10,0,true);
""" + bind("gv_host","") + """
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorTop,0,0,StringExternal("Title"),Color(100,100,100),false,2.0);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
    DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Item/A"));
    DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Item/B"));
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);
""" + bind("gv_box","Control") + """
    return true;
}
void Register(){gt_make=TriggerCreate("Build");TriggerAddEventMapInit(gt_make);}
void InitMap(){Register();}
void Read(){DialogControlGetSelectedItem(gv_box[1],1);}
"""
for kind in ("Pulldown", "ListBox"):
    script=source.replace("Pulldown",kind)
    code,report=generate(script,(),(),expanded=True)
    assert "SharedList50" in report and "Supported\tControl\tgv_box[i0]" in report, report[:1200]
    assert not index(code)["errors"]
    def verify(body):
        stream=list(tokens(script+body))
        verify_registered(stream,pairs(stream),report.splitlines())
        return verify_shared_ui(stream,pairs(stream),report.splitlines())
    assert verify(code)==2
    for mutation in ("Missing list label", "UMSF50_ListCapture(k,p,", '+"ObservedRows48")!=2+1', "(k,p,false)", "(k,0,true)"):
        broken=code.replace(mutation,mutation.replace("2+1","3+1") if "Rows" in mutation else "Oops"+mutation)
        try:
            verify(broken)
        except ValueError:
            continue
        raise AssertionError(mutation)
    for old,new in (("if (p>0) { UMSF50_ListCapture", "if (p<0) { UMSF50_ListCapture"),
                    ("UMSF50_ListCapture(k,p,", "UMSF50_ListCapture(k,i0,")):
        assert old in code
        try:
            verify(code.replace(old,new))
        except ValueError:
            continue
        raise AssertionError(old)
for bad in (source.replace("PlayerGroupAll(),100","PlayerGroupSingle(2),100"),
            source+"void Leak(){ Unknown(gv_box[1]); }",
            source+"void Append(){ DialogControlAddItem(gv_box[1],PlayerGroupAll(),StringExternal(\"Extra\")); }"):
    assert "SharedList50" not in generate(bad,(),(),expanded=True)[1]


checkbox=source[:source.index("void Read")].replace("Pulldown", "CheckBox")
checkbox="\n".join(line for line in checkbox.splitlines() if not line.strip().startswith(("DialogControlAddItem", "DialogControlSelectItem")))
checkbox+="""
trigger gt_Checked;
bool gt_Checked_Func(bool testConds,bool runActions) {
    if (EventDialogControl()==gv_box[EventPlayer()]) {
        libNtve_gf_SetDialogItemChecked(gv_box[EventPlayer()],false,PlayerGroupSingle(EventPlayer()));
    }
    return true;
}
void Init() {
    gt_Checked=TriggerCreate("gt_Checked_Func");
    TriggerAddEventDialogControl(gt_Checked,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeChecked);
}
"""
code,report=generate(checkbox,(),(),expanded=True)
assert "SharedCheck49" in report and "SharedLabels" in report, report[:900]
assert verify(checkbox+code)==2
assert "SharedCheck49" not in generate(checkbox.replace("EventPlayer()", "2"),(),(),expanded=True)[1]
print("PASS shared lists and decorated checkbox")
