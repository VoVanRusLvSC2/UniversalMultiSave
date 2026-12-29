"""Shared release and compiler check for conflicting per-field verdicts."""
from collections import Counter

from ..native import core


def field_counts(rows):
    return Counter(core.field_counts(list(rows)))
