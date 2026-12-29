"""Validate variant selection and the worker continuation together."""
from ..native import core


def verify(stream, ends, rows):
    if any(row.startswith("VariantPanel50\t") for row in rows):
        core.verify_wait_ui(stream, rows, "variants")
