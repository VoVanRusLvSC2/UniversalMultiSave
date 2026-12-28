"""Query Recovery for initializer ownership and forward typed facts to Rust."""
import json

from ..analysis.call_graph import current_effects
from ..frontend.recovery_ast import _catalog, _parser_input, _worker_parser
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
    vm, _ = _worker_parser()
    source = "bool Entry(){\n" + declarations + "\n" + initial + "\n}"
    parsed = vm.get("umsEntryAssignments")(_parser_input(source))
    if not parsed or not name.startswith("gt_"):
        raise ValueError("dynamic local initializer")
    if rectangles is not None and "RegionRect" in initial:
        both = source + "\nbool Worker(){\n" + actions + "\n}"
        rectangles.update(json.loads(vm.get("umsEntryRectangles")(_parser_input(both)) or "[]"))
    return core.entry_init(owner, actions, parsed, set(timers), set(rectangles or ()))


def guarded_entry(fn):
    check, run = core.entry_flags(fn.kind, fn.arguments)
    vm, _ = _worker_parser()
    source = _parser_input("bool Test(){\n" + fn.body + "\n}")
    parsed = vm.get("umsGuardedEntry")(source, check, run)
    if not parsed:
        raise ValueError("unresolved callback initialization")
    return core.entry_guard(parsed, check, run)


def bank_barriers(actions):
    if "BankWait" not in actions:
        return {}
    vm, _ = _worker_parser()
    pairs = vm.get("umsBankBarriers")("bool Test(){\n" + actions + "\n}")
    return dict(json.loads(pairs)) if pairs else {}
