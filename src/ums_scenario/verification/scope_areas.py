"""Check domain and loop dimensions with the native scope verifier."""
from ..native import core
from .packed_tokens import matching_names


def verify_scopes(stream, ends, rows):
    rows = list(rows)
    if (matching_names(stream, "UMSF50_ScopeSave") or
            any(r.startswith("ScopeRegion50\t") or "\tRead-only map scope." in r for r in rows)):
        core.verify_scopes([t.text for t in stream], rows)
