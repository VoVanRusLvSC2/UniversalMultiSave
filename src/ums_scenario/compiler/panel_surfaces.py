"""Apply native layout proofs to the current field inventory."""
from ..frontend.recovery_ast import index
from ..native import core


def bind(source, routes, folder, report, startup, permanent, includes, positioned):
    tree = index(source)
    if tree["errors"] or not tree.get("panelSurfaces"):
        return {}
    panels = [tuple(row) for row in tree["panelSurfaces"]]
    edges = [tuple(row) for row in tree.get("startupEdges", ())]
    graph = edges, set(startup), dict(permanent), set(includes)
    rules = {field: list(map(tuple, entries)) for field, entries in routes}
    plans = {}
    for row, message, field, path, initial, note in core.panel_surfaces(
            panels, graph, rules, folder, report):
        plans[field] = path, initial
        if initial == -1:
            positioned.add(field)
        report[row] = message
        report.append(note)
    return plans


def runtime(lines):
    from ..templates import galaxy

    for marker, template in (("bool UMSF49_StockState(", "StartupPosition48"),
                             ("bool UMSF49_FadeMatches(", "GraphControl49")):
        if not any(marker in line for line in lines):
            lines.append(galaxy(template))
    lines.append(galaxy("PanelSurface50"))
