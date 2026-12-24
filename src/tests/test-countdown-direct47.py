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
code,report=generate(source,(),(),expanded=True)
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

from pathlib import Path
import sys
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.analysis.globals import ScriptState
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_bindings,tokens,pairs
verify_worker(code)
assert "Supported\ttimer\tgv_timer\tPrivate countdown timer." in report
external=ScriptState()
external.include_names.add("gv_window")
assert "UMSX_RetirePrivateTimer" not in generate(source,(),(),expanded=True,scripts=external)[0]
for invalid in [None,"UMSX_RetirePrivateTimer","UMSX_TimerGetDuration"]:
    stream=list(tokens(code if invalid is None else code.replace(invalid+"(", "Other(",1)))
    try:
        verify_startup_bindings(stream,pairs(stream),report.splitlines())
    except ValueError as err:
        assert invalid and "Missing startup" in str(err)
    else:
        assert invalid is None
restore=code.split("void UMS_AutoRestore() {")[1]
proof=restore[restore.index("if (UMS_LoadInt(k)==-1)"):].split('    k="')[0]
vm.eval("""
let error="",known=true,remaining=6,paused=false,mode=1;
function DataTableSetString(_,key,value){error=value}
function UMS_LoadInt(){return mode}
function UMS_LoadBool(key){return key.endsWith("Known")?known:key.endsWith("Check47")}
function UMS_LoadReal(key){return key.endsWith("Left47")?6:20}
function UMSX_TimerGetDuration(){return 20}
function UMSX_TimerGetRemaining(){return remaining}
function UMSX_TimerPaused(){return paused}
function UMSX_Expired(){return false}
function check(){error="";"""+proof+"}")
assert vm.eval("gv_timer=null;mode=-1;check();!error")
assert vm.eval("mode=1;check();error.includes('creation failed')")
assert vm.eval("gv_timer=TimerCreate();check();!error")
assert vm.eval("remaining=7;check();error.includes('remainder')")
assert vm.eval("remaining=6;paused=true;check();error.includes('pause')")
assert vm.eval("paused=false;known=false;check();error.includes('Unobserved')")
assert vm.eval("mode=-1;check();error.includes('retained')")
assert vm.eval("mode=0;check();error.includes('presence')")
print("PASS private countdown existence, remainder, pause and corrupt state, external escape and packed verification")

from ums_scenario.templates import galaxy
import re
assert "Supported\tTimerWindow\tgv_window\tPrivate countdown window." in report
for fn in ("UMSX_PrivateWindow47","UMS_WindowState"):
    for flag in ("true","false"):
        call=fn+"(k,gv_window,"+("gv_timer," if fn=="UMSX_PrivateWindow47" else "")+flag+")"
        assert code.count(call)==1
        stream=list(tokens(code.replace(call,"Removed()")))
        try: verify_startup_bindings(stream,pairs(stream),report.splitlines())
        except ValueError as err: assert fn in str(err)
        else: raise AssertionError(call)
js=galaxy("PrivateWindow").replace("void UMSX_PrivateWindow47(string key,int id,timer owner,bool save)",
                                  "function inspectWindow(key,id,owner,save)")
vm.eval("""
let bits=0,visible=0,swap=false;
const c_maxPlayers=4,c_playerTypeUser=1,c_playerStatusActive=1,IntToString=String;
function UMS_SaveInt(k,v){bits=v}
function UMS_LoadInt(){return bits}
function UMS_LoadBool(){return live}
function TimerWindowVisible(i,p){if(i<=0) throw Error();return (visible&(1<<p))!==0}
function UMS_GetMappedPlayer(p){return p===3?0:swap?3-p:p}
function PlayerStatus(){return 1}
function PlayerType(){return 1}
function verifyWindow(id=2){error="";inspectWindow("w",id,gv_timer,false);return error}
"""+re.sub(r"(?m)^    int ","    let ",js))
for cycle in range(100):
    vm.eval(f"visible={2*(cycle%8)};live=true;swap=false;inspectWindow('w',1,gv_timer,true);")
    assert vm.eval("!verifyWindow()")
    assert vm.eval("swap=true;visible=((visible&2)<<1)|((visible&4)>>1);!verifyWindow(101)")
    assert vm.eval("visible^=4;verifyWindow().includes('player 2')")
    assert vm.eval("bits=0;verifyWindow().includes('presence')")
    assert vm.eval("live=false;inspectWindow('w',0,null,true);!verifyWindow(0)&&!!verifyWindow(2)")
assert vm.eval("error='';inspectWindow('w',2,null,true);error.includes('without timer')")
print("PASS private countdown window x100, player swap, hidden, dropped seat, corruption and missing routes")
