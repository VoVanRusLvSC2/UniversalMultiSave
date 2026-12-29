"""Apply a complete native circle registration plan to the script inventory."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def instrument(source, runtime, scripts, clocks, libraries=()):
    if not core.circle_inputs(source, runtime):
        return runtime
    changes = core.instrument_circles(source, runtime, scripts, list(libraries),
                                      list(clocks), _analysis())
    if not changes:
        return runtime
    rewritten, registrations = changes
    scripts.circle_events.update(registrations)
    return rewritten
