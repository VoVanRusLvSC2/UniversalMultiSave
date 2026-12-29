"""Project the Recovery AST trigger families onto registered owner slots."""
from ..native import core


def extract(rows, source, report, fixed, candidates):
    from ..frontend.recovery_ast import index
    if not candidates:
        return []
    tree = index(source)
    if tree["errors"]:
        return []
    declarations = dict(tree["state"].get("dispatch", ()))
    if not declarations:
        return []
    chosen = core.dispatch_select(rows, candidates, declarations, fixed)
    if not chosen:
        return []
    removed = {row for row, *_ in chosen}
    replaced = {item[1] for item in chosen}
    rows[:] = [row for i, row in enumerate(rows) if i not in removed]
    report[:] = [line for i, line in enumerate(report) if i not in replaced]
    report.extend(item[-1] for item in chosen)
    # This representation is included in the UMS12 schema signature.
    return [(root, tuple(sizes), targets) for _, _, root, sizes, targets, _ in chosen]


emit = core.dispatch_emit


def call(table, phase):
    return core.dispatch_call(table[0], phase)
