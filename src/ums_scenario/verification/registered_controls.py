"""Check registered slots across preflight, owned reconstruction and layout drain."""
from ..native import core
from ..compiler.ui_candidates import Origin, slots


verify_sequences = core.verify_sequences
relative_checks = core.relative_checks
_families = core.registered_families


def describe(report, profiles, windows=None):
    """Only registered field slots are eligible, including during report rewrites."""
    pending = slots(report, Origin.REGISTERED_CONTROL, Origin.REGISTERED_DIALOG)
    candidates = [(i, "Control" if report[i].origin is Origin.REGISTERED_CONTROL else "Dialog", path)
                  for path, i in pending.items()]
    edits, records = core.registered_report(report, candidates, profiles, windows or {})
    for index, value in edits:
        report[index] = value
    report.extend(records)


def verify(stream, ends, rows):
    # The full owner pass verifies ordered branches while it computes the
    # excluded replay spans. Standalone callers still need the same check.
    core.verify_branch_order([t.text for t in stream], rows)
    verify_profiles(stream, ends, rows)


def verify_profiles(stream, ends, rows):
    """Match the typed plan to packed calls before validating auxiliary routes."""
    from .variant_panels import verify as verify_variants
    from .mixed_controls import verify as verify_mixed
    from .graph_controls import verified_routes

    verify_variants(stream, ends, rows)
    built = [r.split("\t") for r in rows if r.startswith("BuilderControl49\t")]
    words = [token.text for token in stream]
    private, lists, selections, children = core.verify_registered(
        rows, verify_mixed(rows, built), verified_routes(rows), words)
    if private:
        from .private_windows import verify as verify_private
        verify_private(words, ends, rows)
        return
    if lists:
        from .list_controls import verify_rows
        verify_rows(words, rows, selections, children)
    from .staged_children import verify_staged
    from .selector_arrays import verify_selectors
    verify_staged(words, ends, rows, built)
    verify_selectors(words, ends, rows, built)
