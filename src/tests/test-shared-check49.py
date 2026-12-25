"""Exercise stock group-wide checkboxes with seat-specific wildcard callbacks."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate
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
void Build() {
    playergroup group;
    int seat;
    DialogCreate(500,400,c_anchorCenter,-10,0,true);
""" + bind("gv_host","") + """
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeCheckBox);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,5,0);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),100,20);
""" + bind("gv_box","Control") + """}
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
}"""
code,report=generate(source,(),(),expanded=True)
assert "SharedCheck49" in report and "Supported\tControl\tgv_box[i0]" in report, (index(source)["triggers"],index(source).get("sharedChecks"),report[:400])
assert not index(code)["errors"]


def verify(script):
    stream=list(tokens(script))
    return verify_shared_ui(stream,pairs(stream),report.splitlines())


assert verify(source+code)==2
for old,new in (("EventDialogControl()==gv_box[EventPlayer()]", "EventDialogControl()==gv_box[1]"),
                ("c_invalidDialogControlId","gv_box[1]"), ("c_playerAny","1")):
    changed=source.replace(old,new)
    assert "SharedCheck49" not in generate(changed,(),(),expanded=True)[1]
    try:
        verify(changed+code)
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS shared checkbox event player, wildcard registration and packed route")

extracted = source.replace("    if (EventDialogControl()", "    UMSX_Action8(); return true; }\nbool UMSX_Action8() {\n    if (EventDialogControl()")
assert verify(extracted+code)==2
try:
    verify(extracted.replace("UMSX_Action8();","UMSX_Action9();")+code)
except ValueError:
    pass
else:
    raise AssertionError("unreachable comparison")
