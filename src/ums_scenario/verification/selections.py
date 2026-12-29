"""Check the packed tokens independently of the selection plan."""
from ..native import core


def verify_selections(stream, ends, rows):
    return core.verify_selections(stream, rows)
