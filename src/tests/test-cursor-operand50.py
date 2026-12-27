"""Read the loop selector at publication only. Do not invent a scalar slot."""
from ums_scenario.frontend.recovery_ast import index


def facts(selector, extra=""):
    tree=index("""
int gv_window;
int[9] gv_item;
string[9] gv_names;
void Build(){
    DialogControlCreate(gv_window,c_triggerControlTypeButton);
    libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringToText(gv_names[@read]),PlayerGroupAll());
    gv_item[@read]=DialogControlLastCreated();
}
""".replace("@read",selector)+extra)
    assert not tree["errors"]
    return tree["widgets"]


for op in ("IntLoopCurrent", "IntLoopCurrentDeprecated", "PlayerGroupLoopCurrent", "PlayerGroupLoopCurrentDeprecated"):
    state=facts(op+"()")
    assert state["widgetOwners"]==[["gv_item[]","Control","gv_window"]]
    assert state["claimSlots"][0][1] is None
    assert not state["recipes"]
    assert not facts(op+"(1)")["widgetOwners"]
    assert not facts(op+"()", "int "+op+"(){return 2;}")["widgetOwners"]
    assert not facts(op+"()", "int "+op+";")["widgetOwners"]
assert not facts("Other()")["widgetOwners"]
