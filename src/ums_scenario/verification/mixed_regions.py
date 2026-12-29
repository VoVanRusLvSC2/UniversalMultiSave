"""Bridge physical map IDs and the packed geometry transaction."""
from ..native import core
from .packed_tokens import matching_names


def verify(stream, ends, rows, manifest=None):
    rows = list(rows)
    if (matching_names(stream, "UMSF49_MixedAllowed") or
            any(r.startswith(("MixedRect49\t", "RectangleWitness50\t")) for r in rows)):
        core.verify_mixed_regions([t.text for t in stream], rows,
                          None if manifest is None else list(manifest))
