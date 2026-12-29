"""Cross-check the packed prepare/preflight routes against indexed UI plans."""
from ..native import core


def verify_indexed_families(stream, ends, rows):
    """The native verifier derives phase boundaries from the packed tokens."""
    return core.verify_indexed_families(stream, rows)


def verify_motion_panels(stream, ends, rows):
    return core.verify_wait_ui(stream, rows, "motion")[1]


def verify_overlays(stream, ends, rows):
    return core.verify_wait_ui(stream, rows, "overlays")[2]


def verify_frame_controls(stream, ends, rows):
    return core.verify_wait_ui(stream, rows, "controls")[3]


separate_window_claims = core.separate_window_claims
