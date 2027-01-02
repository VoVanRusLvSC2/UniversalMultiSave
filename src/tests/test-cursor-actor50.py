"""An actor cursor must never become the source of a UI reconstruction."""
import json

from ums_scenario.analysis.cursor_flow import linked_widgets
from ums_scenario.catalog.cursor_natives import cursor_helpers
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import _signatures, index

core = json.loads(_signatures())["core"]
scale = "libNtve_gf_SetScale"
helpers = dict(cursor_helpers(core))
assert helpers[scale][0] == 4
assert set(helpers[scale][1]) == {
    scale, "libNtve_gf_ActorMsg1", "libNtve_gf_ActorMsg2",
    "libNtve_gf_Convert3DVectorToString", "FixedToString",
}
changed = dict(cursor_helpers(dict(core, FixedToString=["string", "fixed"])))
assert scale not in changed and "libNtve_gf_KillModel" in changed

source = """
int gv_root;
int gv_image;
int gv_item;
trigger gt_init;
bank gv_store;
void Decorate(){
    ActorSend(libNtve_gf_ActorLastCreated(),libNtve_gf_SetScale(1.0,2.0,3.0,0.0));
    BankValueSetFromString(gv_store,"A","B","C");
}
bool Boot(bool test,bool run){
    if(!run){return true;}
    DialogCreate(10,20,c_anchorCenter,0,0,false);
    gv_root=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(gv_root,250,20,c_anchorTop,0,0,StringToText("Start"),Color(100,100,100),false,2.0);
    gv_item=DialogControlLastCreated();
    Decorate();
    return true;
}
void InitMap(){gt_init=TriggerCreate("Boot");TriggerAddEventMapInit(gt_init);}
"""


def linked(text, outside=()):
    tree = index(text)
    assert not tree["errors"]
    facts = linked_widgets(tree["widgets"], set(outside))
    return any(facts["widgetOwners"][row[0]][0] == "gv_item" for row in facts["rawControls"])


assert linked(source)
adapter, report = generate(source, [], [], expanded=True)
assert "Supported\tControl\tgv_item\tBuilder stock control." in report
assert "ChildPresence48\tControl\tgv_item\tgv_root" in report
assert not any(call in adapter for call in ("Decorate(", "ActorSend(", "BankValueSetFromString("))
for expression, dependency in (
    ("libNtve_gf_SetZ(1.0)", "libNtve_gf_ActorMsg1"),
    ("libNtve_gf_SetOpacity(0.0,1.0)", "libNtve_gf_ActorMsg2"),
    ("libNtve_gf_SetTintColor(null,1.0,0.0)", "ColorGetComponent"),
    ("libNtve_gf_DialogItemImage(gv_image,1)", "DialogControlGetPropertyAsString"),
):
    variant = source.replace("libNtve_gf_SetScale(1.0,2.0,3.0,0.0)", expression)
    assert linked(variant), expression
    assert not linked(variant, [dependency]), dependency
for name in (*helpers[scale][1], "ActorFrom", "BankValueSetFromString", "Decorate"):
    assert not linked(source, [name]), name
assert not linked(source.replace("3.0,0.0", "3.0"))
assert not linked(source.replace("3.0,0.0", "DialogControlLastCreated(),0.0"))
assert not linked(source.replace('"C"', "Other()"))
assert not linked(source + "actor ActorFrom(string s){DialogControlLastCreated();return null;}")
silent = "GameOver(1,c_gameOverDefeat,false,false);"
cargo = 'UnitCargoCreate(null,"Marine",1);'
tail = "if(UnitIsValid(null)){" + cargo + silent + "}"
gameplay = source.replace("Decorate();", tail)
assert linked(gameplay)
for symbol in ("UnitIsValid", "UnitCargoCreate", "GameOver"):
    assert not linked(gameplay, [symbol])
adapter, report = generate(gameplay, [], [], expanded=True)
assert "Supported\tControl\tgv_item\tBuilder stock control." in report
assert report.count("AbsoluteLayout47\tControl\tgv_item") == 1
assert "UMSX_StockLayout47(gv_item,true);" in adapter
assert "UMSX_CheckStockLayout47(k,gv_item,true);" in adapter
assert not any(call in adapter for call in ("GameOver(", "UnitCargoCreate("))
for bad in (
    silent.replace("false,false", "false,true"),
    silent.replace("false,false", "false"),
    silent.replace("(1,", "(DialogControlLastCreated(),"),
    silent + "gv_image=DialogControlLastCreated();",
    cargo.replace(",1)", ",DialogControlLastCreated())"),
    "if(UnitIsValid(null,null)){}",
):
    assert not linked(gameplay.replace(tail, bad)), bad
assert not linked(gameplay + "void GameOver(int p,int r,bool a,bool b){}")
print("PASS independent actor, gameplay and bank calls, transitive shadowing and nested UI reads")
