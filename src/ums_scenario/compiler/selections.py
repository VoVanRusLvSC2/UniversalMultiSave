"""Compile non-owning references after their owning arrays have been replayed."""
from dataclasses import dataclass, field

from ..native import core
from ..source import shape


@dataclass(frozen=True)
class Selection:
    target: str
    dimensions: tuple
    parent: str | None
    native: str | None = field(default=None, repr=False)

    dialog: bool = field(default=False, repr=False)

    # Keep this frozen dataclass in the UMS12 schema signature. The values
    # used for capture, reconstruction and peer checks are compiled in Rust.
    def transfer(self, action, field, loops, key_line, checks, conflicts):
        code, guards = core.selection_transfer(self, action, field, loops, key_line, conflicts)
        checks.extend(guards)
        return code


def compile_selections(aliases, links, lines, report, raw, pages=None):
    if not aliases and not pages:
        return {}
    plans = {path: Selection(target, tuple(dims), links.get(target), raw.get(target))
             for path, (target, dims) in sorted(aliases.items())}
    for path, (target, dims) in sorted((pages or {}).items()):
        plans[path] = Selection(target, tuple(dims), None, dialog=True)
    code, notes = core.emit_selections(plans)
    lines.extend(code)
    report.extend(notes)
    return plans


def linked_constructors(tree, owners, dimensions, raw, aliases, builders):
    """Allow a new ID only after all of its consumers can be rebound.

    A selection decodes after the owning cells. Relative layout resolves
    later still. Start at recoverable leaves and work toward the anchors.
    Cycles without a proven leaf stay on the existing-handle path.
    """
    from ..analysis.fixed_meters import fixed_links, linked_graph

    facts = tree.get("widgets") or {}
    if not facts.get("linkedControls"):
        return
    graph = linked_graph(facts, owners, dimensions)
    fixed = fixed_links(facts, owners, dimensions, graph)
    selected = {shape(dest): src for dest, (src, _) in aliases.items()}
    resolved = graph.resolve(facts, raw, selected, set(builders), fixed)
    # Preserve the order of earlier independent claims in the report.
    for field in raw.keys() - resolved.keys():
        del raw[field]
    raw.update(resolved)


def dialog_pages(source, rows, windows, excluded, report, reserved=()):
    """Snapshot a reference to a page only when the owner has a Live slot scan."""
    from ..frontend.recovery_ast import _analysis

    filters = set(windows), list(excluded), set(reserved)
    edits = core.selected_pages(_analysis(), source, rows, filters, report)
    result = {}
    for field, owner, index, text, usage in edits:
        path, _, axes = rows[field]
        target, _, dims = rows[owner]
        rows[field] = path, "Dialog", axes
        result[path] = target, dims
        report[index] = text
        if usage:
            report.append(usage)
    return result


def certify_selections(plans, rows, report, lines, stock_checks):
    """Apply the changes only once the entire selection group is valid."""
    edits, notes, helpers, checks = core.certify_selections(plans, rows, report)
    for index, row in edits:
        report[index] = row
    report.extend(notes)
    lines.extend(helpers)
    stock_checks.extend(checks)
