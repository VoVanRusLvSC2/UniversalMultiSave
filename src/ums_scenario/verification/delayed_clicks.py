"""Standalone check for consumers without a live-control inventory."""
from ..native import core


def verify(words, ends, rows):
    core.verify_delayed_clicks(words, rows)
