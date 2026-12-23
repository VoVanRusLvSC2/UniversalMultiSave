from ums_scenario.frontend.recovery_ast import private_countdowns
from ums_scenario.fields import generate

source="""timer gv_timer;
int gv_window;
void Start(){
    if (gv_timer==null) {gv_timer=TimerCreate();}
    TimerStart(gv_timer,30.0,false,c_timeGame);
    if ((TimerGetRemaining(gv_timer)>0.0) && (gv_window==0)) {
        gv_window=TimerWindowCreate(gv_timer,null,true,false);
    }
}
"""
assert private_countdowns(source)=={"gv_window":["gv_timer","null","true","false"]}
for bad in ["Other(gv_timer);","foo=gv_window;","TimerWindowDestroyAll();","other=TimerWindowLastCreated();"]:
    assert not private_countdowns(source+"void Alter(){"+bad+"}")
code,_=generate(source,(),(),expanded=True)
assert "UMS_SaveInt(k,-1);" in code
for escape in ["x=TimerLastStarted();","x=TimerWindowCreate(gv_timer,null,false,false);"]:
    other,_=generate(source+"void Alias(){"+escape+"}",(),(),expanded=True)
    assert "UMSX_RetirePrivateTimer" not in other
    assert "gv_timer=TimerCreate();" in other
assert "gv_timer=TimerCreate();" in code
assert "gv_window=TimerWindowCreate(gv_timer,null,true,false);" in code
assert "TimerWindowDestroy(gv_window); gv_window=0;" in code
print("PASS guarded countdown rebinds a private timer and removes a window created after capture")

import quickjs
vm=quickjs.Context()
vm.eval("""
let gv_window=0,gv_timer=null,live=false,k="window",seq=0,opened=new Map();
function UMS_LoadBool(){return live;}
function UMS_LoadInt(){return live?1:-1;}
function UMSX_Timer(){}
let retired=0;
function UMSX_RetirePrivateTimer(t){if(!t)throw Error("null timer");retired++;}
function TimerCreate(){return {id:++seq};}
function TimerWindowCreate(timer,title,a,b){
 if(!timer||title!==null||!a||b)throw Error("bad constructor");
 opened.set(++seq,timer);
 return seq;
}
function TimerWindowSetTimer(id,timer){if(!opened.has(id))throw Error("stale");opened.set(id,timer);}
function TimerWindowDestroy(id){if(!opened.delete(id))throw Error("double destroy");}
""")
prepare=[s for s in code.splitlines() if "gv_timer=TimerCreate();" in s or "gv_window=TimerWindowCreate(" in s]
assert len(prepare)==2
vm.eval("function restore(){"+chr(10).join(prepare)+"}")
for _ in range(100):
    vm.eval("live=true;gv_timer=null;restore();restore();")
    assert vm.eval("opened.size===1 && opened.get(gv_window)===gv_timer")
    vm.eval("live=false;restore();restore();")
    assert vm.eval("opened.size===0 && gv_window===0 && gv_timer===null")
assert vm.eval("retired") == 100
print("PASS generated countdown restore x100 with new clocks and no future windows")
