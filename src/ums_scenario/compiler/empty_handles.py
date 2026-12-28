"""One explicit bank marker per proven empty cell, including array holes."""

from ..native import core


def statement(phase, kind, value):
    return core.null_statement(phase, kind, value)
