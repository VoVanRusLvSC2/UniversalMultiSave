"""A known timer must retain the saved first interval, including expiry."""
from ums_scenario.frontend.recovery_ast import permanent_triggers, verify_worker
from ums_scenario.fields import generate
from ums_scenario.templates import galaxy
from ums_scenario.analysis.globals import ScriptState
import quickjs

source="""
timer gv_clock;
trigger gt_run;
bool gt_run_Func(bool testConds,bool runActions){return true;}
void InitMap(){
    gv_clock=TimerCreate();
    gt_run=TriggerCreate("gt_run_Func");
    TriggerAddEventTimer(gt_run,gv_clock);
}
void Start(){TimerStart(gv_clock,5.0,true,c_timeGame);}
"""
def fixed(text):
    result=set()
    permanent_triggers(text,timer_fields=["gv_clock"],startup_timers=result)
    return result
assert fixed(source)=={"gv_clock"}
assert not fixed(source+"void Reset(){gv_clock=TimerCreate();}")
assert not fixed(source+"void Pass(){Unknown(gv_clock);}")
assert not fixed(source.replace("gv_clock=TimerCreate();","if (Choice()) {gv_clock=TimerCreate();}"))
assert not fixed(source+"void TimerStart(){}")
code,report=generate(source,[],[],expanded=True)
assert "Supported\ttimer\tgv_clock\tSingle startup timer" in report,report[:200]
assert 'k+"Check47"' in code and 'Timer remainder mismatch' in code
verify_worker(code)
state=ScriptState()
state.include_names.add("gv_clock")
assert "Partial\ttimer\tgv_clock" in generate(source,[],[],expanded=True,scripts=state)[1]

vm=quickjs.Context()
vm.eval("""
let db={},k="T",t=1,left=5,paused=false,dormant=false,expired=false,logical=false,error="";
function UMS_SaveReal(k,v){db[k]=v;}
function UMS_SaveBool(k,v){db[k]=v;}
function UMS_LoadReal(k){return db[k]||0;}
function UMS_LoadBool(k){return !!db[k];}
let duration=10;
function UMSX_TimerGetDuration(){return duration;}
function UMSX_TimerGetRemaining(){return left;}
function UMSX_TimerPaused(){return paused;}
function UMSX_TimerIsPaused(){return logical;}
function UMSX_Expired(){return expired;}
function UMSX_Dormant(){return dormant;}
function DataTableSetString(g,id,v){error=v;}
"""+"function save(){"+galaxy("StartupTimerSave").replace("@timer","t")+"}"+
"function load(){error='';"+galaxy("StartupTimerRestore").replace("@timer","t")+"}")
assert vm.eval("db.TKnown=true;db.TPeriod=10;save();load();!error")
assert vm.eval("duration=7;load();duration=10;error.includes('duration')")
assert vm.eval("left=4;load();error.includes('remainder')")
assert vm.eval("left=5;paused=true;load();error.includes('pause')")
assert vm.eval("paused=false;db.TLoop=true;db.TPeriod=10;left=0;save();left=10;load();!error")
assert vm.eval("left=0;load();error.includes('boundary')")
assert vm.eval("db.TLoop=false;expired=true;logical=false;paused=true;save();load();!error")
assert vm.eval("logical=true;load();error.includes('pause')")
assert vm.eval("expired=false;dormant=true;db.TKnown=false;db.TIdle=true;save();load();!error")
assert vm.eval("dormant=false;load();error.includes('Idle')")
assert vm.eval("db={};load();!error")
print("PASS static timer lifetime, stale intervals, boundary rearm, expired and dormant logical pause")
