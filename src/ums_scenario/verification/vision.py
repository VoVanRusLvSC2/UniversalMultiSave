"""Keep physical includes distinct when auditing the packed visibility state."""
from ..native import core


def verify(stream, ends, rows):
    # The native verifier rebuilds delimiter pairs from this exact stream.
    return core.verify_vision([t.text for t in stream], list(rows))


def verify_cursor(sources, durations=None):
    return core.verify_vision_cursor(list(sources), durations)


def duration_routes(sources, declared):
    return core.vision_area_routes(list(sources), bool(declared))
