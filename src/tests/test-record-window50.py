"""Only static, nonescaping record windows qualify for destructive rollback."""
from ums_scenario.compiler.window_templates import close_releases, owned_windows, window_templates
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.window_records import verify_windows

source = """
struct Seat { timer clock; int window; };
Seat gv_state;
void InitGlobals(){
    gv_state.clock = TimerCreate();
    gv_state.window = c_timerWindowNone;
}
void InitMap(){InitGlobals();}
void Build(){
    TimerWindowCreate(gv_state.clock, StringExternal("Title"), true, false);
    gv_state.window = TimerWindowLastCreated();
    TimerWindowSetStyle(gv_state.window, c_timerWindowStyleVerticalTitleTime, false);
    TimerWindowShow(gv_state.window, PlayerGroupAll(), false);
    TimerWindowSetPosition(TimerWindowLastCreated(), 960, -10);
    TimerWindowShowBorder(gv_state.window, false);
}
void Release(){TimerWindowDestroy(gv_state.window);}
"""
code,report = generate(source,(),(),expanded=True)
assert "WindowRecord50" in report, report[:850]
def check(body):
    stream = list(tokens(body))
    verify_windows(stream,pairs(stream),report.splitlines())

check(code)
packed = code
for name in ("TimerWindowCreate","TimerWindowSetTitle","TimerWindowShowBorder"):
    packed = packed.replace(name+"(", "UMSX_"+name+"(")
def check_package(body):
    stream = list(tokens(body))
    verify_windows(stream,pairs(stream),report.splitlines(),packed=True)
check_package(packed)
for name in ("TimerWindowCreate","TimerWindowSetTitle","TimerWindowShowBorder"):
    try:
        check_package(packed.replace("UMSX_"+name,name,1))
    except ValueError:
        continue
    raise AssertionError("Missing interceptor passed: "+name)
for pos in (code.index("960"),code.rindex("960")):
    try:
        check(code[:pos]+"600"+code[pos+3:])
    except ValueError:
        continue
    raise AssertionError("Corrupt layout passed")
release=close_releases(source,report)
assert "gv_state.window=0;" in release
assert close_releases(release,report)==release

def proof(script,excluded=()):
    return owned_windows(script, window_templates(script), excluded, records={})

assert proof(source)
assert not proof(source,{"gv_state"})
for extra in ("Publish(gv_state);","Publish(gv_state.window);","TimerWindowDestroyAll();",
              "Publish(TimerWindowLastCreated());", "TimerWindowShowBorder(gv_state.window,true);",
              "Seat gv_state;","gv_state.window = 2;"):
    assert not proof(source+"void Run(){"+extra+"}"),extra
array = source.replace("Seat gv_state;", "Seat[8] gv_state;").replace("gv_state.","gv_state[i].")
assert proof(array)
assert not proof(source.replace("TimerWindowSetPosition(", "Publish(); TimerWindowSetPosition("))
assert not proof(source.replace("960", "GetX()"))
assert not proof(source.replace("TimerWindowShowBorder(", "if (flag) TimerWindowShowBorder("))
assert not proof(array+"void Pass(){Copy(gv_state[i]);}")
assert not proof(array+"void Pass(){Copy(gv_state);}")
assert not proof(source+"void Shadow(Seat gv_state){}")
assert not proof(source.replace("void Build()", "void Build(int c_timerWindowStyleVerticalTitleTime)"))
assert not proof(source+"void TimerWindowSetStyle(){}")
assert not proof(array.replace("gv_state[i].clock,", "gv_state[j].clock,"))
assert not proof(array.replace("Destroy(gv_state[i]", "Destroy(gv_state[Next()]"))
print("PASS record window lifetime, alias rejection and packed layout mutations")

# Different localized titles and optional borders are instance data.
again = source[source.index("void Build"):source.index("void Release")].replace(
    "Build()", "BuildAgain()").replace('"Title"', '"Alternate"').replace(
    "TimerWindowShowBorder(gv_state.window, false);", "")
assert proof(source+again)
for mismatch in (again.replace("960", "961"), again.replace("true, false", "false, false"),
                 again.replace("gv_state.clock", "gv_state.other"), again.replace(
                     'StringExternal("Alternate")', "ResolveTitle()")):
    assert not proof(source+mismatch)
code,report = generate(source+again,(),(),expanded=True)
assert "WindowRecord50" in report and "UMSF50_WindowTitle(k)" in code
assert "TimerWindowShowBorder" not in next(line for line in report.splitlines() if line.startswith("WindowRecord50"))
check(code)
try:
    check(code.replace("UMSF50_WindowTitle(k)", "true"))
except ValueError:
    pass
else:
    raise AssertionError("Missing title preflight")
print("PASS multiple localized creators, optional border and title preflight")
