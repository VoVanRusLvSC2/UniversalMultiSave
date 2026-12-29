"""Publish typed startup grids in the compiler's existing UMS12 order."""
from ..frontend.recovery_ast import _analysis
from ..native import core
from ..templates import galaxy


def _plan(source, grids, includes, handoffs=None):
    if not grids or "TriggerAddEventMapInit" not in source:
        return {}, {}, {}, []
    active = handoffs is not None and "UMSF50_GridClaim" not in handoffs.source
    return core.startup_grids(_analysis(), source, set(grids), set(includes),
                              set(handoffs.edits) if active else set(),
                              handoffs.map_script if active else None)


def discover(source, grids, includes):
    return _plan(source, grids, includes)[0]


def bind(graph, source, grids, includes, report, lines, signature, handoffs=None):
    plans, history, edits, notes = _plan(source, grids, includes, handoffs)
    if not plans:
        return
    lines.append(galaxy("StartupGrid50"))
    graph.grid_kinds.update((path, plan[0]) for path, plan in plans.items())
    report.extend(notes)
    signature.entries("startup-grid50", plans)
    if history:
        handoffs.edits.update(edits)
        handoffs.grid_publications = True
        lines.append(galaxy("GridHistory50"))
        graph.grid_history.update(history)
        signature.entries("grid-history50-groups", history)
