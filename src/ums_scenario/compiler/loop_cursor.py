"""Convert suspension-aware loop operands before constructing worker frames."""
import json

from ..native import core


def any_of(terms):
    return core.frame_any(list(terms))


def pin_bounds(actions, body, parked):
    if "IntLoopBegin" not in actions:
        return actions
    from ..frontend.recovery_ast import _parser_input, _worker_parser
    vm, _ = _worker_parser()
    result = vm.get("umsLoopBounds")(_parser_input("bool Test(){\n"+actions+"\n}"))
    lowered, slots = core.pin_bounds(actions, body, list(map(tuple, json.loads(result or "[]"))))
    parked.extend(slots)
    return lowered


def loop_end(previous, nested):
    return core.loop_end(previous if isinstance(previous, str) else "", bool(nested))


def player_loops(actions, declarations, source):
    from ..analysis.call_graph import current_effects
    lowered, slots = current_effects().player_loops(actions, source)
    declarations.extend(slots)
    return lowered
