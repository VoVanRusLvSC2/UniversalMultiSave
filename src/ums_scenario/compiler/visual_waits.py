"""Adapt the editable wait tree to native Recovery visual plans."""
from ..frontend.recovery_ast import _analysis
from ..native import core


lower_blocking_fades = core.lower_blocking_fades


def pin_scroll_controls(actions, declarations):
    return _analysis().pin_scroll(actions, declarations)


def pin_portrait_controls(actions, declarations):
    return _analysis().pin_portraits(actions, declarations)


def transient_panel(actions, body, parked):
    actions, replay = _analysis().transient_panel(actions, body)
    if replay:
        parked.extend([("int", "uwPanel47Image"), ("int", "uwPanel47Phase")])
    return actions, replay


def sequence(actions, audiences, tree, data, locals_, body):
    result = core.bind_sequence(_analysis(), actions, audiences, tree, data, body)
    if result is None:
        return None
    plan, declarations, remaining = result
    data[:] = remaining
    locals_.extend(declarations)
    return plan
