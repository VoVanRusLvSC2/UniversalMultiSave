"""Adapt the editable wait tree to native Recovery visual plans."""
from ..frontend.recovery_ast import _analysis
from ..native import core


lower_blocking_fades = core.lower_blocking_fades


def pin_scroll_controls(actions, declarations):
    return _analysis().pin_scroll(actions, declarations)


def pin_portrait_controls(actions, declarations):
    return _analysis().pin_portraits(actions, declarations)
