"""Validate startup window lifetimes and their complete child inventory."""
from ..native import core


def verify(words, ends, rows, roots, *, packed_script=False):
    core.verify_startup_windows(words, rows, set(roots), packed_script)
