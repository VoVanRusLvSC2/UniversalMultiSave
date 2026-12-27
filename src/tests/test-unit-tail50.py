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
