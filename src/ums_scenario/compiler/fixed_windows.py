"""Publish the Rust planner's edits without replacing other typed candidates."""
from ..frontend.recovery_ast import _analysis, index
from ..native import core
from .ui_candidates import Origin, slots


def bind(source, graph, report, triggers, includes, rows=(), lines=None, builders=(), clocks=None):
    from .dialogs import retains_dialog

    tree = index(source)
    facts = tree["widgets"]
    retained = set(facts.get("fixedHides", ()))
    if retained and (includes.intersection({"UMSL47_HideDialog", "DialogSetVisible", "PlayerGroupAll"})
                     or not retains_dialog(source, tree)):
        retained.clear()
    inputs = (triggers, set(includes), clocks or {},
              slots(report, Origin.BUILDER, Origin.ISOLATED),
              slots(report, Origin.ISOLATED), lines is not None, retained)
    fixed, cells, groups, code, notes, edits = core.startup_windows(
        _analysis(), facts, graph, rows, report, builders or {}, inputs
    )
    for path, slot, width in cells:
        graph.fixed_cells[path] = slot, width
    for parent, members, clock in groups:
        graph.atomic_windows[parent] = tuple(members)
        if clock is not None:
            graph.once_windows[parent] = clock
    if lines is not None:
        lines.extend(code)
    for position, row in edits:
        report[position] = row
    report.extend(notes)
    # List vs tuple and insertion order affect UMS12 schema signatures.
    return {path: (chain, helper) for path, chain, helper in fixed}


def check_window_slots(rows, windows, checks, report):
    """Validate each saved constructor once, even for an already live dialog."""
    from ..verification.bounded_roster import guards

    code, notes = core.emit_window_slots(rows, set(windows))
    for record in report:
        if record.startswith("FixedBounded50\t"):
            checks.extend(guards(record, report))
    checks.extend(code)
    report.extend(notes)
