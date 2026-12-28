"""Native null timer selectors retain their original subscription across loads."""
from ums_scenario.frontend.recovery_ast import permanent_triggers
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.timer_filters import verify_timer_filters

source="""
timer gv_a;
timer gv_b;
trigger gt_gate;
bool Gate(bool c,bool a){
    if (gv_a==EventTimer() || EventTimer()==gv_b) {return true;}
    return false;
}
void InitMap(){
    gv_a=TimerCreate();
    gv_b=TimerCreate();
    gt_gate=TriggerCreate("Gate");
    TriggerAddEventTimer(gt_gate,null);
}
"""
def proof(code):
    filters={}
    result=permanent_triggers(code,timer_fields={"gv_a","gv_b"},startup_timers=set(),timer_filters=filters)
    return filters.get("gt_gate") if "gt_gate" in result else None

assert proof(source)==["gv_a","gv_b"]
for bad in [
    source.replace("gv_b=TimerCreate();",""),
    source.replace("EventTimer()==gv_b","EventTimer()==Next()"),
    source.replace("EventTimer()==gv_b","Other(EventTimer())"),
    source.replace("gv_a==EventTimer()","gv_a==EventTimer(1)"),
    source.replace("gt_gate,null);","gt_gate,null);TriggerAddEventTimer(gt_gate,null);"),
    source+"void Free(){TriggerDestroy(gt_gate);}",
    source+"timer EventTimer(){return gv_a;}",
    source+"void Free(){gv_a=null;}",
]:
    assert not proof(bad),bad

rows=["TimerFilter49\ttrigger\tgt_gate\tGate\tgv_a\tgv_b",
      "Supported\ttrigger\tgt_gate\tSingle startup binding Gate, TriggerAddEventTimer. Timer filter with verified startup operands.",
      "Supported\ttimer\tgv_a\tSingle startup timer. Verified",
      "Supported\ttimer\tgv_b\tSingle startup timer. Verified"]
def verify(code,records):
    stream=list(tokens(code))
    verify_timer_filters(stream,pairs(stream),records)
verify(source,rows)
split=source.replace("bool Gate(", "bool Gate(bool a){UMSW_Run17();return true;} bool UMSW_Run17(")
verify(split,rows)
for code,records in [(split.replace('UMSW_Run17();','UMSW_Run18();'),rows),(source,rows[1:]),(source,rows[:-1]),(source.replace(",null",",gv_a"),rows),
                     (source.replace("gv_b)","gv_a)"),rows),
                     (source.replace("EventTimer()==gv_b","Other(EventTimer())"),rows),
                     (source+source,rows),(source,[rows[0].replace("Gate","Other"),*rows[1:]])]:
    try:
        verify(code,records)
    except ValueError:
        continue
    raise AssertionError("invalid timer filter accepted")
print("PASS timer selector scopes, startup identities, duplicate listeners, missing evidence and remapped operands")

from ums_scenario.compiler.worker import wait_worker
source = """struct Slot { timer lv_clock; };
Slot[3] gv_slots;
"""
body = """// Actions
if (!runActions) {return true;}
Wait(1.0, c_timeGame);
if (EventTimer()==gv_slots[1].lv_clock) { Give(1); }
if (EventTimer()==gv_slots[2].lv_clock) { Give(2); }
return true;
"""
worker, sites, widths = wait_worker("gt_Time", body, 1, source)
assert sites == 1 and widths == {"int": 1}
assert worker.count("EventTimer()") == 3
assert worker.index("uwTimerMask=uwDataint1[uwSlot]") < worker.index("uwTimerMask=0;")
assert worker.rindex("EventTimer()") < worker.index("uwDataint1[uwSlot]=uwTimerMask;")
for seat in (1, 2):
    assert worker.count(f"uwTimerMask & (1<<{seat})") == 1
    assert worker.count(f"Give({seat});") == 1
print("PASS repeated EventTimer comparisons use one saved mask across the wait")
