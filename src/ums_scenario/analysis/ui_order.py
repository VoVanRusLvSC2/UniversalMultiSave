"""Preserve non-UI slots while applying ordered UI dependencies."""
from ..native import core


def _reference(fields, dependencies, preserve_valid):
    from graphlib import TopologicalSorter

    graph = TopologicalSorter()
    for child, parents in dependencies:
        graph.add(child, *parents)
    order = tuple(graph.static_order())
    names = set(order)
    sources = {path: i for i, path in enumerate(fields) if path in names}
    destinations = [i for i, path in enumerate(fields) if path in names]
    if len(destinations) != len(names) or len(sources) != len(names):
        raise ValueError("Incomplete UI dependency graph" if preserve_valid
                         else "Incomplete staged image sequence")
    if preserve_valid and all(sources[p] < sources[c] for c, parents in dependencies for p in parents):
        return []
    return [(dest, sources[path]) for dest, path in zip(destinations, order) if dest != sources[path]]


schedule = _reference if core is None else core.schedule


def reorder(rows, dependencies, *, preserve_valid):
    moves = schedule([row[0] for row in rows], list(dependencies), preserve_valid)
    if not moves and preserve_valid:
        return rows
    result = list(rows)
    for destination, source in moves:
        result[destination] = rows[source]
    return result
