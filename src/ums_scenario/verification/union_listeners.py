"""Audit packed local and union listeners through the native phase verifier."""
from ..native import core


def verify(sources, rows):
    return core.verify_region_listeners(list(sources), list(rows))
