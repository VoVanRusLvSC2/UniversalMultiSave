"""Connect Recovery AST proofs to native circle registration and replay."""
from ..frontend.recovery_ast import _query, _parser_input, call_sites, permanent_triggers
from ..native import core
from .region_observers import EVENT


def _owner(source, key, callback):
    return _query("umsCircleOwner", _parser_input(source), key, callback)


def instrument(source, runtime, scripts, clocks, libraries=()):
    if not core.circle_inputs(source, runtime):
        return runtime
    plans = permanent_triggers(source, clocks, dynamic_circles=True)
    if not plans:
        return runtime
    sites = call_sites(runtime, {EVENT, "UMSX_" + EVENT})
    if not sites:
        return runtime
    changes = core.instrument_circles(runtime, scripts, list(libraries), plans, sites, _owner)
    if not changes:
        return runtime
    rewritten, registrations = changes
    scripts.circle_events.update(registrations)
    return rewritten
