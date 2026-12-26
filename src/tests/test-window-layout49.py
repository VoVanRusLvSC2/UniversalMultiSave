from ums_scenario.fields import generate
source="""timer gv_clock;
int gv_window;
void InitGlobals(){gv_clock=TimerCreate();}
void InitMap(){InitGlobals();}
void Build(){
    TimerStart(gv_clock,5.0,false,c_timeGame);
    TimerWindowCreate(TimerLastStarted(),StringExternal("Title"),true,false);
    TimerWindowSetStyle(TimerWindowLastCreated(),c_timerWindowStyleVerticalTitleTime,false);
    gv_window = TimerWindowLastCreated();
    TimerWindowSetAnchor(TimerWindowLastCreated(),c_anchorTop,0,100);
}
void gf_Unused(){Wait(1.0,c_timeGame);TimerWindowDestroy(TimerWindowLastCreated());}
"""
code,report=generate(source,(),(),expanded=True)

from ums_scenario.compiler.window_templates import window_templates, owned_windows
from ums_scenario.verification.window_records import verify_windows
from ums_scenario.parser.lexer import tokens, pairs

def check(script):
    stream = list(tokens(script))
    verify_windows(stream,pairs(stream),report.splitlines())

assert "WindowLayout49" in report and "Supported\tTimerWindow" in report
check(code)
for fragment in ("c_anchorTop", "c_timerWindowStyleVerticalTitleTime"):
    for pos in (code.index(fragment), code.rindex(fragment)):
        try:
            check(code[:pos]+"other"+code[pos+len(fragment):])
        except ValueError:
            continue
        raise AssertionError(fragment)
assert not owned_windows(source,window_templates(source),{"gf_Unused"})
for extra in ("gf_Unused();", 'TriggerCreate("gf_Unused");', 'TriggerCreate(dynamicName);',
              "Publish(gv_window);","TimerWindowSetAnchor(gv_window,c_anchorTop,1,1);"):
    script=source+"void Run(){"+extra+"}"
    assert not owned_windows(script,window_templates(script)),extra
print("PASS layout replay, unreferenced helper and escapes")
