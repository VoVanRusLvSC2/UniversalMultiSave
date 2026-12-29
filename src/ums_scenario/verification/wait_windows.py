"""Check both halves of local dialog frame I/O in the native verifier."""
from ..native import core


def verify_wait_windows(stream, ends, rows):
    return core.verify_wait_ui(stream, rows, "windows")[0]
