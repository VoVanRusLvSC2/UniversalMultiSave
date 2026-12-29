"""Check private dialog ownership and packed phase transfers in Rust."""
from ..native import core


def verify(words, ends, rows):
    core.verify_private_windows(words, rows)
