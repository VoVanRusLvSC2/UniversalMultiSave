"""Apply the native dynamic registration pass for isolated editor callers."""
from ..editor_transaction import apply, snapshot
from ..frontend.recovery_ast import _analysis
from ..native import core

WATCH_ID = core.WATCH_ID


def instrument_dynamic(root, code, files, unstable, report):
    paths = list(files or {})
    updated, observed, changes, snippets, patches, notes = core.dynamic_plan(
        _analysis(), code, [(str(path), files[path]) for path in paths],
        snapshot(root), set(unstable),
    )
    apply(root, patches, snippets)
    for i, text in changes:
        files[paths[i]] = text
    report.extend(notes)
    return updated, observed
