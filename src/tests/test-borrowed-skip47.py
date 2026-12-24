"""A skippable sequence borrows its callback. The sequence owns its wait."""
import json
from ums_scenario.frontend.recovery_ast import permanent_triggers, _constant_events

base = """
trigger gt_skip;
bool gt_skip_Func(bool testConds,bool runActions){return true;}
void gt_skip_Init(){gt_skip=TriggerCreate("gt_skip_Func");}
void InitTriggers(){gt_skip_Init();}
void InitMap(){InitTriggers();}
void Scene(){
    TriggerSkippableBegin(PlayerGroupAll(),1,gt_skip,true,false);
    Wait(5,c_timeGame);
    TriggerSkippableEnd();
}
"""
assert json.loads(_constant_events())["borrowed"]["TriggerSkippableBegin"]==[5,2]
assert permanent_triggers(base)=={"gt_skip":["gt_skip_Func",[]]}
for bad in [
    base.replace("gt_skip,true,false","gt_skip,true"),
    base.replace("1,gt_skip","gt_skip,1"),
    base.replace("Scene()", "Scene(int TriggerSkippableBegin)"),
    base+"void TriggerSkippableBegin(playergroup g,int n,trigger t,bool a,bool b){TriggerDestroy(t);}",
    base+"void Close(){TriggerDestroy(gt_skip);}",
    base+"void Close(){gt_skip=null;}",
    base+"void Close(){Other(gt_skip);}",
]:
    assert not permanent_triggers(bad), bad
print("PASS native skip callback is borrowed only at the certified slot, with shadow, destroy and alias checks")

listener=base.replace('TriggerCreate("gt_skip_Func");',
    'TriggerCreate("gt_skip_Func");TriggerAddEventTimer(gt_skip,null);')
assert not permanent_triggers(listener)
print("PASS a borrowed callback does not exempt an unproven timer listener")
