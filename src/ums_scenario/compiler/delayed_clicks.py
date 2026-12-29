"""Pass Recovery click evidence to the native planner in report order."""
from ..frontend.recovery_ast import index
from ..native import core


def collect(source, rows, triggers, includes, report):
    tree = index(source)
    facts = tree.get("widgets") or {}
    controls = {path: [tuple(axis) for axis in dims] for path, kind, dims in rows if kind == "Control"}
    routes, evidence = core.collect_clicks(
        [tuple(row) for row in facts.get("delayedClicks", ())],
        facts.get("clicks", [[], []])[0], triggers, controls,
        set(includes), set(tree.get("wholeRecords", ())))
    report.extend(evidence)
    # The schema signature distinguishes lists from tuples.
    return {path: tuple(targets) for path, targets in routes.items()}


def emit(lines, checks, readback, routes):
    bodies, guards, restores = core.emit_clicks(routes)
    lines.extend(bodies)
    checks.extend(guards)
    readback.extend(restores)
