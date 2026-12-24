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
"""+"function save(){"+galaxy("StartupTimerSave").replace("@snapshot",galaxy("TimerSnapshot")).replace("@timer","t")+"}"+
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

array_source="""
timer[3] gv_clock;
trigger gt_run;
bool gt_run_Func(bool testConds,bool runActions){return true;}
void Globals(){
    int slot;
    for(slot=0;slot<=2;slot+=1){gv_clock[slot]=TimerCreate();}
}
void InitMap(){
    Globals();
    gt_run=TriggerCreate("gt_run_Func");
    TriggerAddEventTimer(gt_run,gv_clock[2]);
}
void Start(int i){ TimerStart(gv_clock[i],4.0,false,c_timeGame); }
"""
def array_origins(src):
    known=set()
    callbacks=permanent_triggers(src,timer_fields=["gv_clock[3]"],startup_timers=known)
    return known,callbacks
known,callbacks=array_origins(array_source)
assert known=={"gv_clock[i0]"} and "gt_run" in callbacks,(known,callbacks)
code,report=generate(array_source,[],[],expanded=True)
assert "Supported\ttimer\tgv_clock[i0]\tStartup timer array" in report,report[:450]
assert "UMSX_TimerGetDuration(gv_clock[i0])" in code
verify_worker(code)
for bad in ("slot<=1","slot<2","slot<=3","slot!=2"):
    assert not any(array_origins(array_source.replace("slot<=2",bad)))
for bad in ("gv_clock[1]=TimerCreate();","Unknown(gv_clock[0]);","Unknown(gv_clock);","Globals();"):
    assert not any(array_origins(array_source.replace("Globals();","Globals();"+bad)))
assert not array_origins(array_source.replace("gv_clock[2]","gv_clock[3]"))[1]
assert not array_origins(array_source.replace("gv_clock[2]","gv_clock[Which()]"))[1]
assert not array_origins(array_source.replace("Globals();","").replace("gv_clock[2]);","gv_clock[2]);Globals();"))[1]
assert not any(array_origins(array_source.replace("slot+=1","slot+=2")))
assert not any(array_origins(array_source.replace("slot=0","slot=1")))
assert not any(array_origins(array_source.replace("gv_clock[slot]","gv_clock[0]")))
print("PASS complete startup timer arrays, fixed subscriptions, coverage, ownership, order and bounds")
echo=array_source.replace("false,c_timeGame);", "false,c_timeGame);gv_clock[i]=TimerLastStarted();")
assert array_origins(echo)==(known,callbacks)
literal=echo.replace("gv_clock[i]", "gv_clock[1]")
assert array_origins(literal)==(known,callbacks)
for bad in [
    echo.replace("gv_clock[i]=TimerLastStarted()", "gv_clock[0]=TimerLastStarted()"),
    echo.replace("gv_clock[i]=TimerLastStarted()", "Wait(1.0,0);gv_clock[i]=TimerLastStarted()"),
    echo.replace("gv_clock[i]", "gv_clock[Pick()]"),
    echo.replace("4.0", "Next(i)"),
    echo.replace("void Start(int i)", "int i;void Start()"),
    echo+"timer TimerLastStarted(){return TimerCreate();}",
    echo.replace("TimerLastStarted()", "TimerLastStarted(0)"),
    literal.replace("gv_clock[1]", "gv_clock[3]"),
]:
    assert not any(array_origins(bad)),bad
print("PASS immediate TimerLastStarted self-assignment preserves timer identity only for proven identical slots")

# Execute the generated index/key loops, including the readback pass.
def clock_loop(name):
    start=code.index("i0=0;",code.index("void UMS_Auto"+name+"() {"))
    end=code.index("}",code.index("i0+=1;",start))+1
    return "function "+name+"(){let i0,k;"+code[start:end]+"}"
vm.eval("""
let gv_clock=[{left:1},{left:2},{left:3}];
let IntToString=String;
function UMS_SaveInt(k,v){db[k]=v;}
function UMS_LoadInt(k){return db[k];}
function TimerGetDuration(){return 10;}
function UMSX_Timer(k,v,save){
 if(save){db[k+"Known"]=true;db[k+"value"]=v.left;}
 else v.left=db[k+"value"];
}
UMSX_TimerGetRemaining=v=>v.left;
duration=10;paused=false;expired=false;logical=false;dormant=false;db={};error="";
"""+clock_loop("Save")+clock_loop("PrepareFields")+clock_loop("Restore"))
assert vm.eval("""
Save();
for(let i=0;i<100;i++){
 for(const t of gv_clock)t.left=77;
 PrepareFields(); Restore();
 if(error || gv_clock.some((v,j)=>v.left!==j+1)) throw Error(error || "slot alias");
}
gv_clock[1].left=99;Restore();error.includes("remainder") && error.endsWith("_1")
""")
print("PASS emitted timer slot keys x100, independent remainders and wrong-slot readback")

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_bindings,tokens,pairs
def audit(text):
    stream=list(tokens(text))
    verify_startup_bindings(stream,pairs(stream),report.splitlines())
audit(code)
for invalid in (code.replace("UMSX_Timer(k,gv_clock[i0],false)","UMSX_Timer(k,gv_clock[0],false)"),
                code.replace("UMSX_TimerGetDuration(gv_clock[i0])","0.0",1),
                code.replace('TriggerGetFunction(gt_run)!="gt_run_Func"','TriggerGetFunction(gt_run)!="other"',1)):
    try:
        audit(invalid+"// original checks in a comment cannot substitute for a call")
    except ValueError as err:
        assert "Missing startup" in str(err)
    else:
        raise AssertionError("incorrect timer or callback operand passed")
print("PASS packed startup inventory rejects a changed subscript, missing readback and wrong callback")

record=source.replace("timer gv_clock;","struct Inner { timer time; }; struct Outer { Inner step; int score; }; Outer state;").replace("gv_clock","state.step.time")
def record_timers(text):
    result=set()
    permanent_triggers(text,timer_fields=["state.step.time"],startup_timers=result)
    return result
assert record_timers(record+"void Score(){state.score=7;}")=={"state.step.time"}
for extra in ("Unknown(state);","Unknown(state.step);","Unknown(state.step.time);",
              "state.step.time=TimerCreate();","state=other;","state.step=other;"):
    assert not record_timers(record+"void Reset(){"+extra+"}"),extra
assert not record_timers(record+"void Reset(Outer state){}")
assert not record_timers(record.replace("timer time","int time"))
assert not record_timers(record.replace("state.step.time=TimerCreate();","if (x) { state.step.time=TimerCreate(); }"))
print("PASS nested startup timer lifetime, sibling write, prefix aliases, shadowing and conditional creation")

nested=record.replace("state","gv_state")
compiled,summary=generate(nested,[],[],expanded=True)
assert "Supported\ttimer\tgv_state.step.time" in summary
assert "Supported\ttrigger\tgt_run" in summary
assert compiled.count("UMSX_TimerGetDuration(gv_state.step.time)")>=2
verify_worker(compiled)
other=ScriptState()
other.include_names.add("gv_state")
blocked=generate(nested,[],[],expanded=True,scripts=other)[1]
assert "Partial\ttimer\tgv_state.step.time" in blocked
assert "Partial\ttrigger\tgt_run" in blocked

indexed="""
const int last=2;
struct Entry { timer clock; int other; int[2] numbers; };
Entry[last + 1] gv_array;
void InitGlobals(){
    int i;
    int j;
    for(i=0;i<=last;i+=1){
        gv_array[i].other=0;
        gv_array[i].clock=TimerCreate();
        for(j=0;j<2;j+=1){gv_array[i].numbers[j]=0;}
    }
}
void InitMap(){ InitGlobals(); }
void Start(int i){ TimerStart(gv_array[i].clock, 9.0, false, c_timeGame); }
"""
def indexed_timers(text,path="gv_array[3].clock"):
    result=set()
    permanent_triggers(text,timer_fields=[path],startup_timers=result)
    return result
assert indexed_timers(indexed)=={"gv_array[i0].clock"}
for old,new in (("i<=last","i<last"),("i=0","i=1"),("i+=1","i+=2"),
                ("j+=1","i+=1"),("j=0","i=0"),("other=0","other=Other()"),
                ("gv_array[i].other=0;","break;"),("gv_array[i].other=0;","i+=1;"),
                ("gv_array[i].clock=TimerCreate()","gv_array[0].clock=TimerCreate()"),
                ("last + 1","last + 2"),("const int","int")):
    assert not indexed_timers(indexed.replace(old,new)),new
assert not indexed_timers(indexed+"void Reset(){ Pass(gv_array[1]); }")
assert not indexed_timers(indexed+"void Reset(){ gv_array[2].clock=TimerCreate(); }")
assert not indexed_timers(indexed+"void Reset(int last){}")
assert not indexed_timers(indexed,"gv_array[4].clock")
leaf="struct S { timer[3] clocks; }; S gv_data; void InitGlobals(){int i;for(i=0;i<3;i+=1){gv_data.clocks[i]=TimerCreate();}} void InitMap(){InitGlobals();}"
assert indexed_timers(leaf,"gv_data.clocks[3]")=={"gv_data.clocks[i0]"}
print("PASS record arrays and timer members require exact dimensions, complete initialization and safe sibling loops")

def bound_index(script):
    return permanent_triggers(script,timer_fields=["gv_array[3].clock"])
listen="gt=TriggerCreate(\"Run\");TriggerAddEventTimer(gt,gv_array[2].clock);"
script="trigger gt; bool Run(bool a,bool b){return true;}"+indexed.replace("InitGlobals();","InitGlobals();"+listen)
assert "gt" in bound_index(script)
assert not bound_index(script.replace("[2].clock","[3].clock"))
assert not bound_index(script.replace("[2].clock","[last].clock"))
assert not bound_index(script.replace("InitGlobals();"+listen,listen+"InitGlobals();"))
assert not bound_index(script.replace("gv_array[2].clock","another[2].clock"))
print("PASS record timer event binding requires a literal live slot installed after initialization")

from ums_scenario.frontend.recovery_ast import imported_clocks
lib_clock="""timer lib1_gv_t;
bool Assign_completed=false;
void Assign(){
    if (Assign_completed) {return;}
    Assign_completed=true;
    lib1_gv_t=TimerCreate();
}
void LoadLib(){Assign();}
"""
consumer="""void InitMap(){LoadLib();}
void Start(){TimerStart(lib1_gv_t,4.0,false,c_timeGame);}
"""
def imported(lib=lib_clock,script=consumer):
    return imported_clocks(lib,script,{"lib1_gv_t"})
assert imported()=={"lib1_gv_t":[]}
assert imported(lib_clock+"void Show(){TimerGetElapsed(lib1_gv_t);}")=={"lib1_gv_t":[["TimerGetElapsed",9]]}
for changed in ("if(true){LoadLib();}", "LoadLib();LoadLib();", "LoadLib();Unknown(lib1_gv_t);",
                "LoadLib();lib1_gv_t=TimerCreate();", "LoadLib();Assign_completed=true;"):
    assert not imported(script=consumer.replace("LoadLib();",changed))
assert not imported(lib_clock.replace("completed=false","completed=true"))
assert not imported(lib_clock.replace("lib1_gv_t=TimerCreate();","if(true){lib1_gv_t=TimerCreate();}"))
assert not imported(lib_clock+"void TimerStart(){}")
print("PASS imported clock constructor chain, init guard ownership and external native access lines")
