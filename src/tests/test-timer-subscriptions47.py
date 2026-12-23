"""Stable timer subscriptions require an ordered, serialized constructor."""
from ums_scenario.frontend.recovery_ast import permanent_triggers
from ums_scenario.fields import generate

source = """
timer gv_timer;
trigger gt_Action;
bool gt_Action_Func(bool testConds,bool runActions){ return true; }
void Add(){
    gt_Action=TriggerCreate("gt_Action_Func");
    TriggerAddEventTimer(gt_Action,gv_timer);
}
void Allocate(){
    int idx;
    for(idx=0;idx<4;idx+=1){ Use(idx); }
    gv_timer=TimerCreate();
}
void Register(){ Add(); }
void InitMap(){ Allocate(); Register(); }
void Begin(){ TimerStart(gv_timer,2.0,false,c_timeGame); }
"""
def bound(src):
    return permanent_triggers(src,timer_fields={"gv_timer"})

assert not permanent_triggers(source)
assert bound(source)=={"gt_Action":["gt_Action_Func",["TriggerAddEventTimer"]]}
code,report=generate(source,(),(),expanded=True)
assert "Supported\ttrigger\tgt_Action" in report,report
assert "UMSX_Timer(k,gv_timer,true)" in code and "UMSX_Timer(k,gv_timer,false)" in code
assert code.count('TriggerGetFunction(gt_Action)')>=2
for changed in [
    source.replace("Allocate(); Register();","Register(); Allocate();"),
    source.replace("Allocate(); Register();","if (Ready()){ Allocate(); } Register();"),
    source.replace("Allocate(); Register();","Allocate(); Allocate(); Register();"),
    source.replace("gv_timer=TimerCreate();","if (Ready()) { return; } gv_timer=TimerCreate();"),
    source.replace("gv_timer=TimerCreate();","if (Ready()) { gv_timer=TimerCreate(); }"),
    source.replace("gt_Action,gv_timer","gt_Action,null"),
    source.replace("gt_Action,gv_timer","gt_Action,TimerLastStarted()"),
    source.replace("gv_timer=TimerCreate();","gv_timer=Unknown();"),
    source+"void F(){ gv_timer=TimerCreate(); }",
    source+"void F(){ Other(gv_timer); }",
    source+"void F(timer gv_timer){}",
    source+"void F(){ timer temp=gv_timer; }",
    source+"void F(){ TriggerDestroy(gt_Action); }",
    source+"timer TimerCreate(){return null;}",
    source+"void F(){ TriggerAddEventTimer(gt_Action,gv_timer); }",
]:
    assert not bound(changed),changed
print("PASS timer events require one serialized startup clock, ordered before binding, with no escapes")

helpers=source+'''
void Adjust(timer value){ TimerStart(value,TimerGetRemaining(value)+2.0,false,c_timeGame); }
void Nested(timer ref){ Adjust(ref); }
void More(){ Nested(gv_timer); libNtve_gf_StopTimer(gv_timer); }
'''
assert bound(helpers)
for mutation in ["Cache(value);","Nested(value);","alias=value;","TriggerAddEventTimer(other,value);"]:
    assert not bound(helpers.replace("TimerStart(value,",mutation+" TimerStart(value,")), mutation
assert not bound(helpers+"void libNtve_gf_StopTimer(timer t){ Cache(t); }")
print("PASS transitive timer helpers retain subscriptions only with nonescaping arguments")
