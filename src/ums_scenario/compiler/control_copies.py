"""Keep the existing bank signature shape for native alias verification."""
from ..native import core

filter_families = core.filter_copies
render = core.copy_statement


def certify(copies, staged, signature, report, checks):
    pairs = core.certify_copies(copies, staged, report, checks)
    return (signature, "control-copies48", pairs) if pairs else signature
