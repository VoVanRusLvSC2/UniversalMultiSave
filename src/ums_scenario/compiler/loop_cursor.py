"""Convert suspension-aware loop operands before constructing worker frames."""

from ..native import core


def any_of(terms):
    return core.frame_any(list(terms))


def loop_end(previous, nested):
    return core.loop_end(previous if isinstance(previous, str) else "", bool(nested))
