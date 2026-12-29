"""Check owner relationships and the typed registration inventory."""
from ..native import core


def verify_live_owners(stream, ends, rows, *, packed_script=False):
    from .registered_controls import verify_profiles

    count = core.verify_owners(stream, rows, packed_script)
    verify_profiles(stream, ends, rows)
    return count
