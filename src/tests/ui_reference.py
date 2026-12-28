"""Pre-migration UI algorithms, retained for randomized comparisons."""
from collections import defaultdict
import re
from ums_scenario.analysis.ui_graph import OwnerEdge, shape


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


def _reference_edge(expr, declaration, dimensions, child_dims):
    if shape(expr) != shape(declaration):
        return None
    axes = tuple(re.findall(r"\[([^\]]+)\]", expr))
    if len(axes) != len(dimensions):
        return None
    limits = dict(child_dims)
    for axis, (_, size) in zip(axes, dimensions):
        if not str(size).isdecimal():
            return None
        if axis.isdecimal():
            if int(axis) >= int(size):
                return None
        elif axis not in limits or not str(limits[axis]).isdecimal() or int(limits[axis]) > int(size):
            return None
    return OwnerEdge(declaration, expr, axes)


def _reference_owners(rows, owners, kinds, excluded):
    candidates = defaultdict(list)
    dims = {}
    for path, kind, loops in rows:
        dims[path] = loops
        if kind == "Dialog":
            candidates[shape(path)].append(path)
    for child in sorted(kinds):
        expr = owners[child]
        possible = candidates[shape(expr)]
        if len(possible) != 1 or possible[0] in excluded or child in excluded:
            continue
        parent = possible[0]
        edge = _reference_edge(expr, parent, dims[parent], dims[child])
        if edge is None:
            continue
        capacity = None
        if len(dims[child]) == 1 and dims[child][0][0] == "i0" and str(dims[child][0][1]).isdecimal():
            capacity = int(dims[child][0][1])
        yield child, parent, edge.axes, capacity

def resolve_owners(rows, children, excluded):
    owners = dict(children)
    return _reference_owners(rows, owners, set(owners), set(excluded))


def layout_anchors(windows, links):
    edges = dict(windows)
    pending = defaultdict(set)
    for child, parent in links:
        pending[child].add(parent)
    ready = edges.keys() - pending.keys()
    while pending:
        layer = {path for path, parents in pending.items() if parents <= ready
                 and all(edges[path] == edges[p] for p in parents)}
        if not layer:
            break
        for path in layer:
            yield path, pending.pop(path)
        ready.update(layer)
