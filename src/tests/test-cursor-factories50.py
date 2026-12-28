"""Cross-library proof for a cursor passing through helpers and group operations."""
from ums_scenario.catalog.cursor_natives import cursor_native_arities
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.cursor_flow import linked_widgets
source="""int gv_root;
int gv_item;
trigger gt_init;
void Inner(int dialogId,int kind) {
    DialogControlCreate(dialogId,kind);
}
void Outer(int kind, int dialogId) {
    Inner(dialogId,kind);
}
void Work() {
    unitgroup lv_group;
    int lv_split;
    libNtve_gf_HideGameUI(DataTableGetBool(true,libNtve_gf_DialogItemEditValue(456,1)),PlayerGroupAll());
    CameraApplyInfo(1,CameraInfoFromId(23),0.0,-1.0,10.0,true);
    CameraSetMouseRotates(1,false);
    CameraSetVerticalFieldOfView(1,false);
    HelpPanelAddTip(PlayerGroupSingle(1),libNtve_gf_FormatTipTitle(StringExternal("Title"),0),
                    libNtve_gf_DialogItemText(123,1),StringToText(""),"");
    GameSetSeed(BoolToInt(true));
    CameraSetMouseRotates(1,libNtve_gf_DialogItemIsChecked(123,1));
    UnitGroupClear(lv_group);
    lv_split=StringFind("ab","b",false);
    Wait(0.25,c_timeReal);
    Outer(c_triggerControlTypeImage,gv_root);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
}
bool Boot(bool test,bool run){
  if(!run){return true;}
  DialogCreate(10,20,c_anchorCenter,0,0,false);
  gv_root=DialogLastCreated();
  libNtve_gf_CreateDialogItemLabel(gv_root,250,20,c_anchorTop,0,0,StringToText("Start"),Color(100,100,100),false,2.0);
  gv_item=DialogControlLastCreated();
  Work();
  return true;
}
void InitMap(){gt_init=TriggerCreate("Boot");TriggerAddEventMapInit(gt_init);}
"""
def inspect(source):
    tree=index(source)
    assert not tree["errors"],tree["errors"]
    return tree["widgets"]


w=inspect(source)
assert len(w["flowControls"])==1
row,symbols=w["flowControls"][0]
assert {"BoolToInt","GameSetSeed","libNtve_gf_DialogItemIsChecked","DialogControlGetPropertyAsBool"}<=set(symbols)
assert {"DataTableGetBool","libNtve_gf_DialogItemEditValue","DialogControlGetPropertyAsString"}<=set(symbols)
assert {"libNtve_gf_HideGameUI","UISetMode","libNtve_gf__StoreGameUIVisibleStates",
        "UIFrameVisible","libNtve_gf_DialogItemText","DialogControlGetPropertyAsText"}<=set(symbols)
assert {"CameraApplyInfo","CameraInfoFromId","CameraSetMouseRotates","CameraSetVerticalFieldOfView",
        "HelpPanelAddTip","libNtve_gf_FormatTipTitle","StringExternal","StringToText"}<=set(symbols)
assert {"Outer","Inner","DialogControlCreate","UnitGroupClear","StringFind",
        "c_timeReal","c_triggerControlTypeImage"}<=set(symbols)
assert linked_widgets(w,set())["rawControls"]==[row]
for dep in symbols:
    assert not linked_widgets(w,{dep})["rawControls"],dep

for old,new in [
    ("DataTableGetBool(true,", "DataTableGetBool("),
    ("DialogItemText(123", "DialogItemText(DialogControlLastCreated()"),
    ("CameraInfoFromId(23)", "CameraInfoFromId()"),
    ('StringExternal("Title"),0', 'StringExternal("Title")'),
    ("StringFind","StringFindUntrusted"),
    ("StringFind","DialogControlLastCreated"),
    ('"ab","b",false','"ab","b"'),
    ("UnitGroupClear(lv_group)", "UnitGroupWaitUntilIdle(lv_group)"),
    ("UnitGroupClear(lv_group)", "UnitGroupClear(DialogControlLastCreated())"),
    ("c_timeReal","lv_split"),
    ("Outer(c_triggerControlTypeImage","Outer(lv_split"),
    ("Outer(c_triggerControlTypeImage","Outer(DialogControlLastCreated()"),
    ("Outer(c_triggerControlTypeImage,gv_root);","if(lv_split==0){Outer(c_triggerControlTypeImage,gv_root);}"),
    ("Inner(dialogId,kind);","Outer(kind,dialogId);"),
    ("Inner(dialogId,kind);","DialogControlLastCreated(); Inner(dialogId,kind);"),
    ("Inner(dialogId,kind);","if(kind!=0){Inner(dialogId,kind);}"),
    ("DialogControlCreate(dialogId,kind);","DialogControlCreate(dialogId,gv_item);"),
]:
    damaged=inspect(source.replace(old,new))
    assert not linked_widgets(damaged,set())["rawControls"],new

signature=["void","unitgroup"]
core={"UnitGroupClear":signature}
entry={"sources":["natives.galaxy"],"sdk":signature,"editor97563":signature}
assert cursor_native_arities({"UnitGroupClear":entry},core)==[["UnitGroupClear",1]]
for bad in (dict(entry,sdk=["int","unitgroup"]),dict(entry,sources=["library"]),
            dict(entry,editor97563=["void","unit"])):
    assert not cursor_native_arities({"UnitGroupClear":bad},core)
print("PASS typed wrapper chain, seat-independent data operations, callback clocks and imported conflicts")

for stmt,dependency in [
    ('libNtve_gf_CreateModelAtPoint("Asset",null);', "ActorFrom"),
    ('libNtve_gf_SetUpgradeLevelForPlayer(1,"Upgrade",2);',"TechTreeUpgradeAddLevel"),
]:
    probe=source.replace("UnitGroupClear(lv_group);",stmt)
    facts=inspect(probe)
    assert linked_widgets(facts,set())["rawControls"]
    assert not linked_widgets(facts,{dependency})["rawControls"]
    assert not linked_widgets(inspect(probe.replace(stmt,stmt.replace(");",",1);"))),set())["rawControls"]
    shadow="void "+dependency+"(){ DialogControlLastCreated(); }\n"
    assert not linked_widgets(inspect(shadow+probe),set())["rawControls"]
print("PASS transitive native library dependencies and local shadows")
