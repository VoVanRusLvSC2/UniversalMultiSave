"""Check the packed control graph and pass only verified links to subchecks."""
from ..native import core


def verify_live_owners(stream, ends, rows, *, packed_script=False):
    from .branch_order import verify_runs
    from .dialog_roots import verify as verify_roots
    from .registered_controls import verify as verify_registered

    words = [token.text for token in stream]
    proven = verify_roots(words, rows)
    # Interleaved repair blocks have an independent exact token contract.
    # Their calls must never satisfy the ordinary per-field property pass.
    built = [row.split("\t") for row in rows if row.startswith("BuilderControl49\t")]
    repairs = verify_runs(words, ends, rows, built)
    count, active, roots, raw, split, guarded = core.verify_owners(stream, rows, proven, repairs)
    verify_registered(stream, ends, rows)
    if active:
        from .cursor_owner import verify as verify_cursor
        from .decorations import verify as verify_decorations
        from .displaced import verify_displaced
        from .fixed_windows import verify as verify_fixed

        verify_cursor(words, ends, rows, guarded)
        verify_decorations(words, ends, rows, raw, split)
        verify_displaced(words, ends, rows, raw)
        verify_fixed(words, ends, rows, roots, packed_script=packed_script)
    return count
