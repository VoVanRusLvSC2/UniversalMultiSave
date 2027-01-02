"""Player-indexed windows share a recipe, but each instance owns its title."""
from ums_scenario.compiler.window_templates import owned_windows, window_templates
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.window_records import verify_windows

init = """
timer[17] gv_clock;
int[17] gv_window;
void InitGlobals() {
    int init_i;
    for (init_i = 0; init_i <= 16; init_i += 1) {
        gv_clock[init_i] = TimerCreate();
    }
    for (init_i = 0; init_i <= 16; init_i += 1) {
        gv_window[init_i] = c_timerWindowNone;
    }
}
void InitMap(){InitGlobals();}
void Hide(int player){TimerWindowShow(gv_window[player], PlayerGroupAll(), false);}
"""
first = """
void Spawn() {
    TimerWindowCreate(gv_clock[EventPlayer()], StringExternal("First"), false, false);
    gv_window[EventPlayer()] = TimerWindowLastCreated();
    TimerWindowSetAnchor(TimerWindowLastCreated(), c_anchorCenter, 0, 0);
    TimerWindowSetFormat(TimerWindowLastCreated(), StringToText("<sectotal/>"));
    TimerWindowShow(TimerWindowLastCreated(), PlayerGroupSingle(EventPlayer()), true);
}
"""
second = first.replace("Spawn", "Revive").replace("First", "Second")
source = init + first + second

def proof(script, excluded=()):
    records = {}
    owned_windows(script, window_templates(script), excluded, records=records)
    return records.get("gv_window[]")

recipe = proof(source)
assert recipe and "gv_clock[i0]" in recipe and "EventPlayer" not in recipe, recipe
assert "TimerWindowSetFormat(gv_window[i0]" in recipe
for name in ("gv_window", "gv_clock", "EventPlayer", "PlayerGroupSingle", "TimerWindowShow"):
    assert not proof(source, {name}), name
for suffix in ("void Leak(){Publish(gv_window[2]);}", "void Leak(){Publish(TimerWindowLastCreated());}",
               "void Shadow(timer gv_clock){}", "int EventPlayer(){return 1;}",
               "void PlayerGroupSingle(){}", "void Stop(){TimerWindowDestroyAll();}"):
    assert not proof(source + suffix), suffix
assert not proof(source.replace("int[17]", "int[9]"))
for bad in (second.replace("gv_clock[EventPlayer()]", "gv_clock[3]"),
            second.replace("gv_window[EventPlayer()]", "gv_window[0]"),
            second.replace("PlayerGroupSingle(EventPlayer())", "PlayerGroupSingle(2)"),
            second.replace("sectotal", "sec"), second.replace("false, false", "true, false"),
            second.replace('StringExternal("Second")', 'ReadTitle()')):
    assert not proof(init + first + bad), bad

code, report = generate(source, (), (), expanded=True)
rows = report.splitlines()
record = [r for r in rows if r.startswith("WindowRecord50\tTimerWindow\tgv_window[i0]\t")]
assert len(record) == 1, [r for r in rows if "gv_window" in r or "gv_clock" in r]
def check(body, evidence):
    stream = list(tokens(body))
    verify_windows(stream, pairs(stream), evidence)

check(code, rows)
for body, evidence in ((code.replace("UMSF50_WindowTitle(k)", "true"), rows),
                       (code, rows + record), (code, [r for r in rows if r not in record]),
                       (code.replace("gv_clock[i0]", "gv_clock[2]"), rows)):
    try:
        check(body, evidence)
    except ValueError:
        continue
    raise AssertionError("Invalid clock, title or window record was accepted")
print("PASS player-indexed window recipes and independent clock/title checks")
