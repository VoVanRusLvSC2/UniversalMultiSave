"""Resolve Recovery owner expressions against concrete checkpoint fields.

A variable declaration and an expression using it need not have the same
axes. Preserve the expression on each edge, including permutations and
constant cells. The declaration owns the bank prefix and the loop bounds.
"""
from collections import defaultdict
from dataclasses import dataclass, field
from .ui_order import reorder
from ..native import core
import re

from ..keys import binding_key
from ..source import shape


def grid_key(path):
    axes = re.findall(r"\[(i\d+)\]",path)
    if not axes or axes!=[f"i{i}" for i in range(path.count("["))]:
        raise ValueError(f"Unverified grid axes {path}")
    return '"'+binding_key(path,"Control")+'"' + "".join('+"_"+IntToString('+axis+')' for axis in axes)


@dataclass(frozen=True)
class OwnerEdge:
    declaration: str
    expression: str
    axes: tuple[str, ...]

    def bank_key(self):
        prefix = '"' + binding_key(self.declaration, "Dialog") + '"'
        return prefix + "".join('+"_"+IntToString(' + axis + ')' for axis in self.axes)


@dataclass
class UIGraph:
    edges: dict[str, OwnerEdge] = field(default_factory=dict)
    windows: dict[str, list[str]] = field(default_factory=dict)

    player_heads: dict = field(default_factory=dict)
    selection_sources: dict[str, str] = field(default_factory=dict)
    selectors: dict = field(default_factory=dict)
    delayed_clicks: dict = field(default_factory=dict)
    panel_routes: dict = field(default_factory=dict)
    samples: dict[str, int] = field(default_factory=dict)
    once_windows: dict[str, str] = field(default_factory=dict)
    atomic_windows: dict = field(default_factory=dict)
    fixed_windows: dict = field(default_factory=dict)
    stock_slots: dict = field(default_factory=dict)
    fixed_cells: dict = field(default_factory=dict)
    image_cells: dict = field(default_factory=dict)
    image_defaults: dict = field(default_factory=dict)
    image_sequences: dict = field(default_factory=dict)
    image_windows: set = field(default_factory=set)
    layout_groups: dict[str, tuple[str, ...]] = field(default_factory=dict)
    scalar_hosts: dict[str, str] = field(default_factory=dict)
    art_history: set[str] = field(default_factory=set)
    family_history: bool = False
    panel_shells: dict = field(default_factory=dict)
    grid_history: set[str] = field(default_factory=set)
    grid_kinds: dict[str, str] = field(default_factory=dict)
    conditional_children: dict[str, tuple[str, ...]] = field(default_factory=dict)
    builder_surfaces: set[str] = field(default_factory=set)
    parked_windows: set[str] = field(default_factory=set)
    private_windows: dict[str, tuple[str, ...]] = field(default_factory=dict)
    cursor_owners: dict[str, str] = field(default_factory=dict)
    inherited_labels: set[str] = field(default_factory=set)
    branch_runs: dict = field(default_factory=dict)
    built: dict = field(default_factory=dict)
    scroll_labels: dict = field(default_factory=dict)
    journal_lists: dict = field(default_factory=dict)
    builder_lists: dict = field(default_factory=dict)
    builder_anchors: dict = field(default_factory=dict)
    grid_anchors: dict = field(default_factory=dict)
    named_anchors: dict[str, tuple[str, int]] = field(default_factory=dict)
    capacities: dict[str, int] = field(default_factory=dict)
    registered_windows: dict = field(default_factory=dict)
    relative_hosts: dict = field(default_factory=dict)
    registered_samples: dict[str, int] = field(default_factory=dict)
    registered: dict = field(default_factory=dict)
    profiles: set[str] = field(default_factory=set)
    fixed_meters: dict[str, int] = field(default_factory=dict)
    anchors: dict[str, set[str]] = field(default_factory=dict)

    def bind_layout(self, widgets):
        """Layout edges run after allocation. Reject missing or cyclic endpoints."""
        sites = widgets.get("widgetOwners", ())
        fields = {shape(path): path for path in self.edges}
        pending = defaultdict(set)
        for site, host in widgets.get("relativeControls", ()):
            child = fields.get(sites[site][0])
            if child:
                pending[child].add(fields.get(host))
        # A binding to an anchor needs its handle and placement, not its caption.
        # Deferred placement can use different axes, but both must share a window.
        if core is not None:
            windows = [(name, edge.expression) for name, edge in self.edges.items()]
            links = [(child, parent) for child, parents in pending.items() for parent in parents]
            self.anchors.clear()
            for child, parents in core.layout_anchors(windows, links):
                self.anchors[child] = set(parents)
            return
        ready = self.edges.keys() - pending.keys()
        self.anchors.clear()
        while pending:
            layer = {path for path, parents in pending.items() if parents <= ready
                     and all(self.edges[path].expression == self.edges[p].expression for p in parents)}
            if not layer:
                break
            for path in layer:
                self.anchors[path] = pending.pop(path)
            ready.update(layer)

    def dependencies(self):
        edges = {child: (edge.declaration,) for child, edge in self.edges.items()}
        for members in self.atomic_windows.values():
            for previous, child in zip(members, members[1:]):
                edges[child] += (previous,)
        return edges

    def order(self, rows):
        """Keep unrelated passes in place. Move only graph members."""
        if not self.edges:
            return rows
        return reorder(rows, self.dependencies().items(), preserve_valid=True)


def resolve_edge(expr, declaration, dimensions, child_dims):
    if core is None:
        return _reference_edge(expr, declaration, dimensions, child_dims)
    axes = core.resolve_owner(expr, declaration, [(i, str(n)) for i,n in dimensions],
                         [(i, str(n)) for i,n in child_dims])
    return None if axes is None else OwnerEdge(declaration, expr, tuple(axes))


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


def build(rows, owners, kinds, excluded, report):
    """Consume only AST-resolved typed owners. Never guess parents by prefix."""
    graph = UIGraph()
    if core is None:
        resolved = _reference_owners(rows, owners, kinds, excluded)
    else:
        declarations = [(path, kind, [(axis, str(extent)) for axis, extent in dims])
                        for path, kind, dims in rows if kind == "Dialog" or path in kinds]
        children = [(child, owners[child]) for child in sorted(kinds)]
        resolved = core.resolve_owners(declarations, children, list(excluded))
    for child, parent, axes, capacity in resolved:
        expr = owners[child]
        edge = OwnerEdge(parent, expr, tuple(axes))
        if capacity is not None:
            graph.capacities[child] = capacity
        graph.edges[child] = edge
        graph.windows.setdefault(parent, []).append(child)
        report.append(f"WindowEdge49\tControl\t{child}\t{parent}\t{expr}")
    for parent, children in graph.windows.items():
        report.append(f"WindowRoot49\tDialog\t{parent}\t{len(children)}")
    return graph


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
