"""Expose the compiler's ordered range checks to the bank writer and tests."""
from ..native import core


def guards(record, rows):
    return core.bounded_guards(record, rows)
