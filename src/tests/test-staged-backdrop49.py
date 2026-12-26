from ums_scenario.compiler.dialogs import project_families
import re
source="""int gv_ui; int gv_caption;
trigger gt_show;
void InitGlobals(){gv_ui=c_invalidDialogId;gv_caption=c_invalidDialogControlId;}
bool Show(bool testConds,bool runActions){
 if(!runActions){return true;}
 Wait(0.8,c_timeGame);
 DialogCreate(393,80,c_anchorTopLeft,6,425,true);
 Wait(0.0,c_timeGame);
 gv_ui=DialogLastCreated();
 DialogControlCreate(gv_ui,c_triggerControlTypeImage);
 Wait(0.0,c_timeGame);
 DialogSetImageVisible(gv_ui,false);
 Wait(0.0,c_timeGame);
 libNtve_gf_CreateDialogItemLabel(gv_ui,381,67,c_anchorTopLeft,6,6,StringExternal("Param/Value/7BC0CF78"),Color(100,100,100),false,0.0);
 Wait(0.0,c_timeGame);
 gv_caption=DialogControlLastCreated();
 Wait(0.0,c_timeGame);
 return true;
}
void Register(){gt_show=TriggerCreate("Show");TriggerAddEventMapInit(gt_show);}
void InitMap(){InitGlobals();Register();}
"""

from ums_scenario.analysis.overwritten_controls import retain_controls

result=retain_controls({},source)
assert result.count("gv_umsOverlay49_")==3, result
assert result==retain_controls({},result)
assert result.count("Wait(")==source.count("Wait(")
prefix = " Wait(0.0,c_timeGame);\n"
shifted = retain_controls({},source.replace(" DialogCreate",prefix+" DialogCreate"))
assert re.findall(r"gv_umsOverlay49_\w+", shifted)==re.findall(r"gv_umsOverlay49_\w+", result)
block = source[source.index(" DialogCreate"):source.index(" return true;")]
double = source.replace(block,block+block)
assert retain_controls({},double)==double
closed={}
builders,children,private=project_families(result,closed_windows=closed)
assert len(closed["gv_ui"])==2 and closed["gv_ui"]==private["gv_ui"]
assert closed["gv_ui"][0].startswith("gv_umsOverlay49_")
assert closed["gv_ui"][1]=="gv_caption"
for bad in (source.replace("Wait(0.0","Wait(1.0"),
            source.replace("DialogSetImageVisible","Use(DialogControlLastCreated());DialogSetImageVisible"),
            source.replace("DialogSetImageVisible(gv_ui","DialogSetImageVisible(gv_other"),
            source.replace("TriggerAddEventMapInit(gt_show);","TriggerAddEventMapInit(gt_show);Register();"),
            source.replace("gv_ui=c_invalidDialogId;","")):
    assert retain_controls({},bad)==bad
print("PASS staged background retention, order, original waits and late cursor reads")
