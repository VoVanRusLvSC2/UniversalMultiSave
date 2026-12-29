"""Only committed continuations can justify a UI binding or a report row."""
from pathlib import Path
from unittest.mock import patch
from xml.etree import ElementTree as ET

from ums_scenario import waits
from ums_scenario.analysis.globals import StagedBindings
from ums_scenario.compiler.custom import bind_local_entries


def build(bindings):
    root = ET.fromstring("""<TriggerData><Root><Item Type="Trigger" Id="00000001"/>
        </Root><Element Type="Trigger" Id="00000001"><Action Id="A"/></Element></TriggerData>""")
    return waits.expand_waits(root, """trigger gt_One;
bool gt_One_Func(bool testConds, bool runActions) {
    // Actions
    if (!runActions) {return true;}
    Wait(1.0, c_timeGame);
    Print("UMSW_Call(uwSlot, uwDelay=SoundLengthSync( UMSW_LineTime(uwSlot,");
    return true;
}
""", staged_bindings=bindings)


state = StagedBindings()
_, worker, report = build(state)
assert "ResumableWait\t1\tgt_One" in report and "Blocked" not in report, report
assert "ChildContinuation" not in report and "EstimatedAudio" not in report
assert state == {1: ("gt_One", ())} and "UMSW_Run1" in worker

# The worker may have written slot evidence before the site count is checked.
# Fail that later check and ensure no stale UI proof leaks into field planning.
compile_worker = waits.wait_worker


def damaged(*args, **kwargs):
    worker, count, sizes = compile_worker(*args, **kwargs)
    kwargs["staged_bindings"].record(1, ["widget"], [("widget", "cell")])
    return worker, count + 1, sizes


state = StagedBindings()
state[10] = ("existing", ())
with patch.object(waits, "wait_worker", damaged):
    _, _, report = build(state)
assert "unmatched waits" in report and "ResumableWait" not in report
assert state == {10: ("existing", ())} and not state.frames and not state.staged_images

trial = StagedBindings()
trial[1] = ("discarded", ())
trial.record(1, ["old"], [("old", "cell")], ["stale"])
trial[1] = ("final", ())
trial[2] = ("other", ())
trial.publish(state, {1: ("final",), 2: ("another",)})
assert state[1] == ("final", ()) and 2 not in state
assert not state.frames and not state.staged_images

# A helper reservation belongs to the whole registration family. Rejection
# of the second registration also rolls back the first worker's estimates.
source = """trigger a;
trigger b;
bool Handle(bool check, bool run) {
    if (!run) { return true; }
    Delay();
    return true;
}
void Register() {
    a = TriggerCreate("Handle");
    b = TriggerCreate("Handle");
}
"""


class Recursion:
    def __init__(self):
        self.entries = {"existing": 1}

    def expand(self, body, helpers):
        self.entries["Delay"] = 2
        return body, []


def attempt(handle, *args, **kwargs):
    if handle == "b":
        raise ValueError("second registration")
    return "worker", 1, {"actor": 1}


recursion = Recursion()
workers = {}
bound, log = bind_local_entries(
    {Path("Example.galaxy"): source}, [("a", "Handle", 1), ("b", "Handle", 2)],
    {"Delay": True}, workers, 8, source, False, recursion, attempt,
)
assert not bound and not workers and recursion.entries == {"existing": 1}
assert len(log) == 1 and "second registration" in log[0], log
print("PASS worker accounting, rejected registrations and staged UI bindings")
