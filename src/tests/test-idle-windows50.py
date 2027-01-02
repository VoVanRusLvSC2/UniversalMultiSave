"""Inactive timer window slots stay in the bank and never invoke engine getters."""
import quickjs

from ums_scenario.fields import generate
from ums_scenario.compiler.window_templates import unused_windows, window_templates
from ums_scenario.verification.null_handles import verify_null_handles
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.frontend.recovery_ast import index

source = """timer[5] gv_clocks;
int[5] gv_windows;
void gf_ShowCountdown ();
void gf_ShowCountdown () {
    TimerStart(gv_clocks[EventPlayer()], 30.0, false, c_timeGame);
    TimerWindowCreate(TimerLastStarted(), StringExternal("Countdown"), true, false);
    TimerWindowSetStyle(TimerWindowLastCreated(), c_timerWindowStyleVerticalTitleTime, false);
    gv_windows[EventPlayer()] = TimerWindowLastCreated();
    TimerWindowSetAnchor(TimerWindowLastCreated(), c_anchorRight, 0, -100);
    TimerWindowShow(TimerWindowLastCreated(), PlayerGroupAll(), false);
    libNtve_gf_WaitForTimer(TimerLastStarted(), 0.0, false);
    TimerWindowDestroy(TimerWindowLastCreated());
}"""
code, report = generate(source,[],[],expanded=True)

assert not index(code)["errors"]
assert "Supported\tTimerWindow\tgv_windows[i0]\tAST invariant zero." in report
assert "IdleWindow50\tTimerWindow\tgv_windows[i0]\tgf_ShowCountdown\t5" in report
assert "TimerWindowSetTimer(gv_windows" not in code
assert "UMS_WindowState(k,gv_windows" not in code


def check(text, evidence):
    stream = list(tokens(text))
    verify_null_handles(stream, pairs(stream), evidence.splitlines())


check(code, report)
for changed, rows in (
    (code.replace("gv_windows[i0]=c_timerWindowNone;", "gv_windows[0]=c_timerWindowNone;"), report),
    (code.replace("i0<5", "i0<4"), report),
    (code.replace('UMS_LoadInt(k)!=1', 'true'), report),
    (code, report.replace("IdleWindow50", "Missing")),
    (code, report.replace("\t5\n","\t4\n")),
):
    assert (changed,rows)!=(code,report)
    try:
        check(changed,rows)
    except ValueError:
        continue
    raise AssertionError("unverified idle slot")


def proof(text, excluded=()):
    return unused_windows(text, set(window_templates(text)), excluded)


assert proof(source)=={"gv_windows[]": ("gf_ShowCountdown","5")}
for name in ("gf_ShowCountdown","gv_windows","TriggerCreate","TimerWindowLastCreated"):
    assert not proof(source, [name])
for tail in (
    "void Live(){gf_ShowCountdown();}",
    "void Live(){Install(gf_ShowCountdown);}",
    'void Live(){Register("gf_ShowCountdown");}',
    "void Live(string name){TriggerCreate(name);}",
    "void Live(){gv_windows[1]=0;}",
    "void Live(){Observe(gv_windows[2]);}",
    "void Live(int gv_windows){}",
    "void gf_ShowCountdown(){}",
    "void gf_Another(){gv_windows[1]=TimerWindowLastCreated();}",
    "void Live(){",
):
    assert not proof(source + tail), tail
assert not proof(source.replace("gf_ShowCountdown", "InitMap"))
assert not proof(source.replace("int[5] gv_windows;", "int[5] gv_windows = Other();"))
assert "IdleWindow50" not in generate(source+"void Live(){gf_ShowCountdown();}",[],[],expanded=True)[1]

from ums_scenario.analysis.globals import scan_scripts
from xml.etree import ElementTree
for tail in ("gf_ShowCountdown();", 'Register("gf_ShowCountdown");'):
    helpers = {"lib.galaxy": "void FromLib(){"+tail+"}"}
    state = scan_scripts(ElementTree.fromstring("<TriggerData/>"),source,helpers)
    assert "IdleWindow50" not in generate(source,[],[],expanded=True,scripts=state)[1]

# Extract the exact generated loops. No hand-coded checkpoint semantics.
from ums_scenario.presentation import binding_key
key = binding_key("gv_windows[i0]","TimerWindow")
runtime = []
for title, phase in (("capture","Save"),("preflight","CheckFields"),("restore","Restore")):
    start = code.index("UMS_Auto"+phase+"(")
    cursor = code.index('k="'+key+'"',start)
    head = code.rindex("i0=0;",start,cursor)
    end = code.index("}",code.index("i0+=1;",cursor))+1
    runtime.append("function "+title+"(){let i0,k;"+code[head:end]+" return true;}")
vm = quickjs.Context()
vm.eval("\n".join(runtime))
vm.eval("""
const c_timerWindowNone=0;
let gv_windows=[0,0,0,0,0],bank={},issue="";
const UMS_LoadInt=k=>bank[k]||0, UMS_SaveInt=(k,v)=>bank[k]=v;
const DataTableSetString=(_,key,msg)=>issue=key,IntToString=String;
for(let n=0;n<100;n++){
    if(!capture() || Object.keys(bank).length!==5 || !preflight()) throw Error("capture");
    gv_windows=gv_windows.map(()=>0);
    if(!restore() || issue || gv_windows.some(x=>x!==0))throw Error("unexpected window");
}
const key=Object.keys(bank)[3];
delete bank[key];
if(preflight() || issue!=="UMS.Block")throw Error("missing marker");
issue="";bank[key]=1;gv_windows[4]=17;
if(preflight() || issue!=="UMS.Block" || gv_windows[4]!==17)throw Error("occupied slot");
issue="";capture();
if(issue!=="UMS.Block")throw Error("unexpected allocation");
""")
print("PASS disconnected timer slots, include and callback invalidation, 100 transfers, damage and live guards")
