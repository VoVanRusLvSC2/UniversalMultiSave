"""Check complete Galaxy tokens, including the authored grid publishers."""
from ..native import core


def verify_widget_fades(stream, ends, rows):
    return core.verify_widget_fades(stream, rows)
