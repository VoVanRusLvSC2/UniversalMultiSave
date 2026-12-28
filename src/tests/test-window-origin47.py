"""Timer window setup may precede the permanent binding."""
import quickjs
from ums_scenario.fields import generate, window_templates

source="""timer gv_clock;
int gv_window;
void StartClock(){
    TimerStart(gv_clock,12.0,false,c_timeReal);
    TimerWindowCreate(TimerLastStarted(),StringExternal("Clock"),true,false);
    TimerWindowSetStyle(TimerWindowLastCreated(),c_timerWindowStyleVerticalTitleTime,false);
    gv_window = TimerWindowLastCreated();
    TimerWindowSetAnchor(TimerWindowLastCreated(),c_anchorTop,0,100);
}"""
template=window_templates(source)["gv_window"]
assert "TimerWindowCreate(gv_clock," in template and "TimerWindowSetStyle" in template
assert "TimerWindowSetAnchor" in template and "TimerLastStarted" not in template
assert window_templates(source.replace("\n"," "))["gv_window"]==template
for bad in [
    source.replace("TimerWindowSetStyle(", "Wait(1,c_timeGame);TimerWindowSetStyle("),
    source.replace("c_timerWindowStyleVerticalTitleTime", "DecideStyle()"),
    source.replace("TimerWindowLastCreated(),c_timer", "foreign,c_timer"),
    source.replace('StringExternal("Clock")', "ComputeTitle()"),
    source.replace("TimerWindowCreate(", "Other();TimerWindowCreate("),
    "void TimerWindowSetStyle(int a,int b,bool c){}"+source,
]:
    assert not window_templates(bad)
indexed=source.replace("gv_clock,","gv_clock[EventPlayer()],").replace(
    "gv_window =","gv_window[EventPlayer()] =")
assert "gv_clock[i0]" in window_templates(indexed)["gv_window[]"]
assert not window_templates(indexed.replace("gv_window[EventPlayer()]", "gv_window[lp_wrong]"))
print("PASS AST timer window setup across style statements, preserved source, rejected effects and index drift")

code,_=generate(source,(),(),expanded=True)
prepare,=[l for l in code.splitlines() if "Window creation failed" in l]
restore,=[l for l in code.splitlines() if "UMS_WindowState(k,gv_window,false)" in l]
assert "TimerWindowLastCreated" not in prepare+restore
from widget_vm48 import install
from ums_scenario.templates import galaxy
vm=quickjs.Context()
assert "UMSF49_CheckWindowPresence" in restore
install(vm,galaxy("WindowRecord49").replace("timer clock","clock"))
vm.eval("""
let k="win",gv_window=0,gv_clock=11,serial=20,live=true,failed=false,error="",style,anchor;
const c_timerWindowStyleVerticalTitleTime=3,c_anchorTop=1,StringExternal=String;
const UMS_LoadBool=()=>live,UMS_LoadInt=()=>0,UMSX_WindowBorder=()=>0;
function DataTableSetString(_,key,v){error=key}
function TimerWindowCreate(t,label,show,elapsed){
 if(t!=11||label!="Clock"||!show||elapsed)throw Error("wrong clock");
 return failed?0:++serial
}
function check(id){if(id!==serial||!id)throw Error("wrong target")}
function TimerWindowSetTimer(id,t){check(id);if(t!==11)throw Error()}
function TimerWindowSetTitle(id,t){check(id);if(t!=="Clock")throw Error()}
function TimerWindowSetStyle(id,s,e){check(id);style=s}
function TimerWindowSetAnchor(id,a,x,y){check(id);anchor=[a,x,y]}
function UMS_WindowState(k,id){check(id)}
function run(){error="";"""+prepare+"\n"+restore+"""}
for(let i=0;i<100;i++){
 gv_window=0;run();let id=gv_window;
 anchor=null;style=0;run();
 if(error||gv_window!==id||style!==3||anchor.join()!=="1,0,100")throw Error("layout");
}
live=false;
let retired=0;
function TimerWindowDestroy(id){if(id!==gv_window) throw Error("wrong window");retired++;}
run();run();
if(error||gv_window!==0||retired!==1)throw Error("vacant slot");
live=true;
failed=true;gv_window=0;run();
if(error!=="UMS.VerifyError"||gv_window!==0)throw Error("failed constructor");
failed=false;gv_clock=null;run();
if(error!=="UMS.VerifyError"||gv_window!==0)throw Error("missing timer");
""")
print("PASS styled countdown window x100, same and fresh IDs, failed create and missing clock")

gap = "if ((delay[EventPlayer()] < 50.0)) { delay[EventPlayer()] += 5.0; }"
def with_gap(statement):
    return indexed.replace("TimerWindowCreate(", statement+" TimerWindowCreate(")
assert window_templates(with_gap(gap)) == window_templates(indexed)
for unsafe in ("TimerStart(other,2.0,false,c_timeReal);", "Wait(1,c_timeGame);",
               gap.replace("5.0","Opaque()"), gap.replace("delay","gv_clock"),
               gap.replace("delay","gv_window"), gap+" else {return;}",
               gap.replace("EventPlayer()", "NextPlayer()")):
    assert not window_templates(with_gap(unsafe)),unsafe
print("PASS indexed clock through disjoint numeric branches without replay")

# The array selector is a syntax node. The same text in a title is authored
# data and must never be replaced with the generated loop counter.
direct = """void Open(int seat) {
    TimerWindowCreate(
        gv_clock[seat],
        StringExternal("seat); TimerWindowLastCreated()"), true, false);
    // Keep this binding separate in the editor.
    gv_window[seat] = TimerWindowLastCreated();
    TimerWindowShow(gv_window[seat], PlayerGroupAll(), false);
    DialogSetVisible(gv_hud[seat], PlayerGroupAll(), true);
    TimerWindowSetAnchor(gv_window[seat], c_anchorCenter, 0, 0);
}"""
template = window_templates(direct)["gv_window[]"]
assert 'StringExternal("seat); TimerWindowLastCreated()")' in template
assert "TimerWindowSetAnchor(gv_window[i0]" in template
assert "TimerWindowShow(" not in template and "DialogSetVisible" not in template
assert window_templates(direct.replace("    // Keep this binding separate in the editor.", "").replace("\n"," "))["gv_window[]"] == template
assert not window_templates(direct.replace("gv_clock[seat]","gv_clock[other]"))
assert not window_templates(direct.replace("StringExternal", "GrantReward"))
assert not window_templates(direct.replace("c_anchorCenter", "Invoke()"))
assert not window_templates(direct.replace("gv_window[seat] =", "Wait(1,c_timeGame); gv_window[seat] ="))
assert not window_templates("void TimerWindowLastCreated(){}"+direct)
for gap in ("Wait(1,c_timeGame);", "if (true) { }", "Foreign();", "DialogSetVisible(gv_hud[seat],Players(),true);"):
    split=direct.replace("TimerWindowSetAnchor(",gap+" TimerWindowSetAnchor(")
    assert "TimerWindowSetAnchor" not in window_templates(split)["gv_window[]"]
print("PASS AST timer window grouping, literal preservation and statement barriers")

for name in ("TimerWindowSetReward", "TimerWindowSetTimer", "TimerWindowSetStyle"):
    assert not window_templates(direct.replace("TimerWindowSetAnchor",name))
assert not window_templates("void TimerWindowSetAnchor(){}"+direct)
src="""timer gv_count;
timer gv_other;
int gv_clock;
void ShowA(){
    TimerWindowCreate(gv_count, StringExternal("First"), true, false);
    gv_clock = TimerWindowLastCreated();
    TimerWindowSetAnchor(gv_clock, c_anchorCenter, 0, 0);
}
"""
src+=src[src.index("void ShowA"):].replace("ShowA","ShowB").replace("gv_count","gv_other")

assert window_templates(src)=={"gv_clock":None}
code,report=generate(src,(),(),expanded=True)
assert 'Partial\tTimerWindow\tgv_clock\tConflicting timer window constructors' in report
assert 'gv_clock=TimerWindowCreate(' not in code
print("PASS ambiguous clocks retain their field without replaying either constructor")
