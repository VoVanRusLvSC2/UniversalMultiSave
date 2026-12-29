"""Pass the complete token stream to the Rust ownership verifier."""
from ..native import core


def verify_panel_repairs(stream, ends, rows):
    return core.verify_panel_repairs([token.text for token in stream], list(rows))
