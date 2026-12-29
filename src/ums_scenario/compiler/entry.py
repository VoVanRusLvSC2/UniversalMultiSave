"""Query Recovery for initializer ownership and forward typed facts to Rust."""
from ..analysis.call_graph import current_effects
from ..frontend.recovery_ast import _analysis, _catalog
from ..native import core

event_catalog = core.EventCatalog(_catalog())
event_values = event_catalog.capture
is_player_response = core.is_player_response
entry_bridge = core.entry_bridge
dispatch_entry = core.dispatch_entry


def entry_only_timer(actions):
    return current_effects().entry_only_timer(actions)


def entry_values(name, owner, declarations, initial, actions, timers=(), rectangles=None):
    if "(" not in initial:
        return initial
    value, areas = _analysis().entry_values(
        (name, owner), (declarations, initial, actions), set(timers), rectangles is not None
    )
    if rectangles is not None:
        rectangles.update(areas)
    return value


def guarded_entry(fn):
    return _analysis().guarded_entry(fn.kind, fn.arguments, fn.body)
