"""Expose the Rust preflight check for standalone adapter tests."""
from ..native import core


def verify_preflight(stream, fields, clocks):
    core.verify_marker_preflight([t.text for t in stream], list(fields), clocks)
