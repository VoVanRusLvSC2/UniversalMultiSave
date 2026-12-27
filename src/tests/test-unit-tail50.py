"""Unit enumeration may follow a control without borrowing its cursor."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.catalog.dialog_effects import unit_tail_arities, control_argument_arities

source = """
struct Overlay { int confirm; };
Overlay gv_menu;
int gv_panel;
bool Setup(bool check,bool run){
    unitgroup items;
    unit current;
    int i;
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_panel,100,50,c_anchorBottom,0,0,StringToText(""),StringToText("OK"),"");
    gv_menu.confirm=DialogControlLastCreated();
    DialogSetVisible(gv_panel,PlayerGroupAll(),false);
    items=UnitGroup(null,c_playerAny,RegionFromId(14),UnitFilter(0,0,0,0),0);
    i=UnitGroupCount(items,c_unitCountAll);
    for (;; i-=1) {
        current=UnitGroupUnitFromEnd(items,i);
        if (current==null) {break;}
        UnitRemove(current);
    }
    return true;
}
"""

def typed(body):
    return any(row[0]=="gv_menu.confirm" for row in index(body)["widgets"]["controlEffects"])

assert typed(source)
assert not typed(source.replace("RegionFromId(14)", "RegionFromId(DialogControlLastCreated())"))
assert not typed(source.replace("UnitRemove(current)", "UnitRemove(current,current)"))
assert not typed(source+"void UnitRemove(unit u) { Consume(DialogControlLastCreated()); }")
assert not typed(source.replace("UnitRemove(current)", "Other(current)"))
assert unit_tail_arities({"UnitRemove":["void","unit"]})==[["UnitRemove",1]]
assert not unit_tail_arities({"UnitRemove":["bool","unit"]})
assert not control_argument_arities({"UnitRemove":["void","unit"]})
print("PASS unit loops after a control, nested cursor reads, unknown calls and signature conflicts")

src = """int gv_dialog;
int gv_name;
trigger gt_next;
bool Show(bool check,bool run) {
    if(run){
        libNtve_gf_CreateDialogItemLabel(gv_dialog,300,30,c_anchorTop,0,0,StringExternal("Name"),Color(100,100,100),false,0.0);
        gv_name=DialogControlLastCreated();
        DialogSetVisible(gv_dialog,PlayerGroupAll(),true);
        TriggerEnable(TriggerGetCurrent(),false);
        TriggerEnable(gt_next,true);
    }
    return true;
}
"""


def named_label(script):
    return any(row[0] == "gv_name" for row in index(script)["widgets"]["controlEffects"])


assert named_label(src)
for changed in (
    src.replace("return true;", "Use(DialogControlLastCreated()); return true;"),
    src.replace("TriggerGetCurrent()", "Unknown()"),
    src.replace("gt_next,true", "gt_next,DialogControlLastCreated()>0"),
    src.replace("gt_next,true", "gt_next,true,true"),
    src.replace("if(run)", "int gv_name; if(run)"),
    src + "void TriggerEnable(trigger t, bool b){ Consume(DialogControlLastCreated()); }",
    src.replace("if(run)", "while(run)"),
):
    assert not named_label(changed),changed
print("PASS global label publication and joined outer suffix, unknown or shadowed dispatch and loop rejection")
