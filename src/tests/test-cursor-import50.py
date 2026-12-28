"""An imported factory replaces LastCreated only after its arguments run."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.cursor_flow import linked_widgets
from ums_scenario.catalog.cursor_natives import cursor_factories


def typed(source, outside=()):
    tree = index(source)
    assert not tree["errors"]
    facts = linked_widgets(tree["widgets"], set(outside))
    return any(facts["widgetOwners"][row[0]][0] == "gv_first" for row in facts["rawControls"])


factory = "libCamp_gf_CreateDialogItemInGrid"
library = 'include "TriggerLibs/CampaignLib"'
kind = "c_triggerControlTypeButton"
call = f'{factory}(DialogLastCreated(),{kind},c_anchorTop,0.0,0.0,4.0,1.0,StringToText("Next"));'
source = library + """
int gv_first;
int gv_panel;
int gv_second;
trigger gt_init;
bool Boot(bool test,bool run){
    if(!run){return true;}
    DialogCreate(10,20,c_anchorCenter,0,0,false);
    gv_panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_panel,150,40,c_anchorCenter,0,0,StringToText(""),StringToText("Click"),"");
    gv_first=DialogControlLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    DialogCreate(20,30,c_anchorCenter,0,0,true);
    @create
    gv_second=DialogControlLastCreated();
    return true;
}
void InitMap(){
    gt_init=TriggerCreate("Boot");
    TriggerAddEventMapInit(gt_init);
}
"""
valid = source.replace("@create", call)
assert typed(valid)
for dep in (factory, kind, "DialogControlCreate"):
    assert not typed(valid, [dep]), dep
for bad in ("", "if(run){" + call + "}", call.replace("1.0,", ""),
            call.replace(kind, "gv_panel"), call.replace("0.0,", "DialogControlLastCreated(),", 1)):
    assert not typed(source.replace("@create", bad)), bad
assert not typed(valid.replace(library, ""))
assert not typed(valid.replace(library, library + "\nvoid " + factory + "(){Use(DialogControlLastCreated());}"))
signature = ["int","int","int"]
create = "DialogControlCreate"
catalog = {create:dict(sdk=signature,editor97563=signature)}
assert cursor_factories(catalog,{create:signature})
assert not cursor_factories(catalog,{create:["void","int","int"]})
assert not cursor_factories({},{create:signature})
print("PASS imported creator, shadowed symbols, conditional paths, argument cursor reads and signature drift")

# Gameplay actions can intervene between publication and the next allocation.
# They do not consume the old UI cursor, but all four imports remain dependencies.
actions = {
    "CatalogEntryScope": 'CatalogEntryScope(1,"Marine")',
    "UnitWeaponAdd": 'UnitWeaponAdd(null,"A","B")',
    "UnitWeaponRemove": 'UnitWeaponRemove(null,"A")',
    "UnitBehaviorRemovePlayer": 'UnitBehaviorRemovePlayer(null,"Buff",1,2)',
}
for name, action in actions.items():
    text = source.replace("@create", action+";"+call)
    assert typed(text), name
    assert not typed(text, [name]), name
    assert not typed(text.replace(action, action[:-1]+",0)")), name
print("PASS gameplay dependencies and native arity checks")
