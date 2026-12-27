"""Exercise the actual mod and preflight under seat changes and corrupt records."""
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import index

mod = (Path(__file__).resolve().parents[1]/"mod/Values.galaxy").read_text("utf-8-sig")
window = mod[mod.index("void UMS_WindowState("):mod.index("// Restore only properties of a ping")]
check = galaxy("WindowRecord49")
assert not index(window+check)["errors"]
vm = quickjs.Context()
install(vm,check.replace("timer clock","clock"))
install(vm,window)
vm.eval("""
let bank=new Map(), seats=0, error="", ignored=false, border=0;
const c_maxPlayers=5, ums_dest=[0,3,1,0,2], c_playerTypeUser=1,c_playerStatusActive=1;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0,ums_src=0,ums_sec=0;
const UMSX_BankKeyExists=(_,s,k)=>bank.has(k),UMS_LoadInt=k=>bank.get("I"+k)||0;
const UMS_LoadBool=k=>bank.get("B"+k),UMS_SaveInt=(k,v)=>bank.set("I"+k,v);
let DataTableValueExists=()=>false,DataTableSetString=(_,k,v)=>error=v;
const PlayerType=()=>1,PlayerStatus=()=>1,IntToString=String;
const UMSX_WindowBorder=()=>border,UMSX_TimerWindowShowBorder=(_,v)=>border=v?1:2;
function PlayerGroupSingle(p){if(!p)throw Error("dropped seat");return p}
function TimerWindowVisible(w,p){return !!(seats&(1<<p))}
function TimerWindowShow(w,p,v){if(!ignored) seats=v?seats|(1<<p):seats&~(1<<p)}
function valid(){return UMSF49_TimerWindowRecord("x")}
if(valid())throw Error("missing presence");
bank.set("BxLive",false);
if(!valid())throw Error("absent window");
bank.set("BxLive",true);
for(let i=0;i<100;i++){
    seats=i%2?2:0; border=i%3;
    UMS_WindowState("x",5,true);
    if(!valid())throw Error("hidden or visible window");
    seats=22;
    UMS_WindowState("x",7,false);
    if(error||seats!==(16+(i%2?8:0)))throw Error(error||"wrong seat");
    TimerWindowShow(7,3,i%2===0);
    ignored=true;
    UMS_WindowState("x",7,false);
    if(!error.includes("player 3"))throw Error("undetected failed restore");
    ignored=false;error="";
}
for(const [k,v] of [["Ix",1],["Ix",32],["IxWindowBorder",3]]){
    const old=bank.get(k);
    bank.set(k,v);
    if(valid())throw Error("bad value "+k);
    bank.delete(k);
    if(valid())throw Error("lost "+k);
    bank.set(k,old);
}
""")
print("PASS window visibility x100, mapped and dropped seats, invalid masks and ignored writes")

from ums_scenario.fields import generate
source="""timer[3] gv_clocks;
int[3] gv_widgets;
void Build(int i) {
    TimerWindowCreate(gv_clocks[i],StringExternal("Title"),true,false);
    gv_widgets[i] = TimerWindowLastCreated();
}
"""
code, report = generate(source, (), (), expanded=True)
assert "TimerWindow" in report
proof = code.split("bool UMS_AutoCheckFields(")[-1].split("return true;")[0]
assert "int i0;" in proof and "UMSF49_TimerWindowRecord(k)" in proof, proof
assert not index(code)["errors"]

from ums_scenario.compiler.window_templates import owned_windows, window_templates
assert "UMSF49_WindowVacancy(k)" in proof
recipe = window_templates(source)
for extra in ("Publish(gv_widgets[i]);", "second = TimerWindowLastCreated();",
              "gv_widgets[i]=other;", "TimerWindowDestroyAll();",
              "TimerWindowShow(gv_widgets[Other()],PlayerGroupAll(),true);"):
    assert not owned_windows(source.replace("}","    "+extra+"\n}"),recipe)
assert not owned_windows(source,recipe,{"gv_widgets"})
def step(fragment):
    return next(row for row in code.splitlines() if fragment in row)
vm.eval("""
let k="x",gv_widgets=[-1],gv_clocks=[17],i0=0,serial=10,current=0,removed=0;
const StringExternal=String, UMS_SaveBool=(k,v)=>bank.set("B"+k,v);
function TimerWindowDestroy(id){if(id!==current) throw Error("stale handle");current=0;removed++}
function TimerWindowCreate(clock){if(clock!==17||current)throw Error("duplicate");return current=++serial}
function TimerWindowSetTimer(id,clock){if(id!==current||clock!==17) throw Error("bad binding")}
function TimerWindowSetTitle(id,t){if(t!=="Title")throw Error("bad title")}
function capture(){""" + step("UMS_SaveBool(k+") + """}
function restore(){""" + step("=UMSF49_RetireWindow(k,") + step("UMSF49_CheckWindowPresence(k,") + """}
for(let j=0;j<100;j++){
    bank.clear(); error=""; ignored=false; border=0;
    gv_widgets[0]=j%2?-1:0; capture();
    if(!UMSF49_WindowVacancy(k))throw Error("invalid vacancy");
    gv_widgets[0]=TimerWindowCreate(17);
    restore();restore();
    if(error||current||gv_widgets[0]!== (j%2?-1:0))throw Error("vacancy lost");
    bank.delete("IxVacant49");
    if(UMSF49_WindowVacancy(k))throw Error("missing vacancy");
    gv_widgets[0]=TimerWindowCreate(17);seats=2;capture();
    TimerWindowDestroy(gv_widgets[0]);gv_widgets[0]=0;
    restore();restore();
    if(error||!current||current!==gv_widgets[0]||!(seats&8))throw Error("bad reconstruction");
    TimerWindowDestroy(current);
}
""")
print("PASS generated indexed window x100 vacancy, future retirement, recreation and duplicate load")

from ums_scenario.compiler.window_templates import close_releases
release = "// \U0001f600\nvoid Drop(int i) { if (i>0) { TimerWindowDestroy(gv_widgets[i]); } else { Other(); } }"
patched = close_releases(release,report)
assert "gv_widgets[i]=0;" in patched and close_releases(patched,report)==patched
assert not index(patched)["errors"]
assert close_releases(release.replace("gv_widgets", "elsewhere"),report)==release.replace("gv_widgets","elsewhere")
print("PASS game-only helper releases, branch boundaries and idempotence")

from ums_scenario.verification.window_records import verify_windows
from ums_scenario.parser.lexer import tokens,pairs
def verify(script):
    stream=list(tokens(script))
    verify_windows(stream,pairs(stream),report.splitlines())
verify(code)
for call in ("UMS_SaveInt(k+\"Vacant49\"", "UMSF49_WindowVacancy(k)", "UMSF49_CheckWindowPresence(k,gv_widgets[i0])",
             "gv_widgets[i0]=UMSF49_RetireWindow","UMS_WindowState(k,gv_widgets[i0],false)"):
    try:
        verify(code.replace(call,"missing"+call))
    except ValueError:
        continue
    raise AssertionError(call)
print("PASS packed slot and key checks reject broken phases")

visibility = "if (i==1) { TimerWindowShow(TimerWindowLastCreated(),PlayerGroupAll(),true); }"
branch = source.replace("}",visibility+"}")
assert owned_windows(branch,recipe)==set(recipe)
assert not owned_windows(branch.replace("i==1","Call()"),recipe)
assert not owned_windows(branch.replace("i==1","i++==1"),recipe)
assert not owned_windows(source.replace("}","TimerWindowDestroy(gv_widgets[EventPlayer()]);}"),recipe)

scalar = source.replace("[3]","").replace("[i]","") + """
void InitGlobals(){gv_clocks=TimerCreate();}
void InitMap(){InitGlobals();}"""
code,report = generate(scalar,(),(),expanded=True)
assert "WindowClock49" in report
verify(code)
try:
    verify(code.replace("gv_clocks,false); TimerWindowSetTitle","other,false); TimerWindowSetTitle"))
except ValueError:
    pass
else:
    raise AssertionError("incorrect clock accepted")
vm.eval("""
let journal=new Map(),tracker=true;
DataTableValueExists=(_,k)=>journal.has(k);
function DataTableGetTimer(_,k){return journal.get(k)}
function DataTableSetTimer(_,k,v){if(tracker)journal.set(k,v)}
current=35;
for(let i=0;i<100;i++){
    error="";journal.clear();tracker=true;
    UMSF49_WindowClock(k,current,17,true);
    if(!error)throw Error("untracked clock");
    error="";
    UMSF49_WindowClock(k,current,17,false);
    UMSF49_WindowClock(k,current,17,true);
    if(error)throw Error(error);
    UMSF49_WindowClock(k,current,18,true);
    if(!error)throw Error("incorrect clock");
    error="";journal.clear();tracker=false;
    UMSF49_WindowClock(k,current,17,false);
    if(!error)throw Error("missing readback");
}
""")
print("PASS startup clock identity, packed assignment, missing and stale references x100")

assert "Supported\tTimerWindow\tgv_widgets\tOwned window." in report
for changed in (scalar.replace("true,false","true,Dynamic()"),
                scalar.replace("gv_widgets =","Other();gv_widgets ="),
                scalar.replace("TimerWindowLastCreated();","TimerWindowLastCreated(); Publish(gv_widgets);"),
                scalar.replace("TimerWindowLastCreated();","TimerWindowLastCreated(); TimerWindowShowBorder(gv_widgets,false);")):
    _, altered = generate(changed,(),(),expanded=True)
    assert "WindowClock49" not in altered

bordered = scalar.replace("TimerWindowLastCreated();", "TimerWindowLastCreated();\n    TimerWindowShowBorder(TimerWindowLastCreated(), true);")
code,report = generate(bordered,(),(),expanded=True)
assert "WindowClock49" in report
verify(code)
vm.eval("""
bank.set("BxLive",true);
for(let state=0;state<3;state++){
    bank.set("IxWindowBorder",state);
    error="";border=state;
    UMSF49_CheckWindowPresence("x",14);
    if(error)throw Error(error);
    border=(state+1)%3;
    UMSF49_CheckWindowPresence("x",14);
    if(!error.includes("border"))throw Error("wrong border accepted");
}
""")
print("PASS constructor border defaults, explicit on and off, changed journal")

try:
    stream=list(tokens(code))
    verify_windows(stream,pairs(stream),[r for r in report.splitlines() if not r.startswith("Supported\ttimer\t")])
except ValueError as exc:
    assert "startup owner" in str(exc)
else:
    raise AssertionError("Missing startup timer accepted")

from ums_scenario.verification.window_records import verify_runtime
runtime = (Path(__file__).resolve().parents[1]/"mod/tracked/Banks.galaxy").read_text("utf-8-sig")
runtime = window + runtime[runtime.index("int UMSX_TimerWindowCreate("):runtime.index("void UMSX_TimerWindowSetTitle")]
stream=list(tokens(runtime))
verify_runtime(stream,pairs(stream),True)
for missing in ("DataTableSetTimer", "TimerWindowVisible(window,q)", "UMS47.Border.", "UMS47.Window."):
    stream=list(tokens(runtime.replace(missing,"obsolete")))
    try:
        verify_runtime(stream,pairs(stream),True)
    except ValueError as exc:
        assert "Stale embedded library" in str(exc)
    else:
        raise AssertionError(missing)
print("PASS stale embedded timer writer and reader rejected")

embedded = Path(__file__).resolve().parents[1]/"UniversalMultiSave.SC2Mod/Base.SC2Data/LibA55E0401.galaxy"
stream=list(tokens(embedded.read_text("utf-8-sig")))
verify_runtime(stream,pairs(stream),True)
print("PASS editor-generated GUI bridge and embedded clock journal")

reset = scalar.replace("InitGlobals(){", "InitGlobals(){gv_widgets=c_timerWindowNone;") + """
int other;
int cnt;
text label;
void Clear(){
    TimerWindowDestroy(gv_widgets);
    TimerWindowDestroy(other);
    cnt=0;
    label=StringExternal("Param/Value/Label");
    gv_widgets=c_timerWindowNone;
}
"""
assert "WindowClock49" in generate(reset,(),(),expanded=True)[1]
for bad in ("Wait(1,c_timeGame);", "if(true){return;}", "Unknown();",
            "TimerWindowShow(gv_widgets,PlayerGroupAll(),true);","cnt=gv_widgets;",
            "gv_widgets=c_timerWindowNone;"):
    assert "WindowClock49" not in generate(reset.replace("cnt=0;",bad),(),(),expanded=True)[1],bad
assert "WindowClock49" not in generate(reset.replace("Destroy(gv_widgets)","Destroy(other)"),(),(),expanded=True)[1]
print("PASS timer window reset paths require matching release and no intervening observable effect")
