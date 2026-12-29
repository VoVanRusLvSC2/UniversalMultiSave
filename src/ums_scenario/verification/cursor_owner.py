"""Validate cursor addresses and phase guards in the packed script."""
from ..native import core


def verify(words, ends, rows, guarded):
    core.verify_cursor_owner(words, rows, guarded)
