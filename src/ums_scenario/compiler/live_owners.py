"""Connect surviving controls to their named dialog across Recovery bindings."""

from ..frontend.recovery_ast import index, tree_analysis
from ..native import core
from ..source import shape
from ..templates import galaxy


def resolve(tree, fields, dimensions=None, include_names=()):
    """Bind each live child to a unique parent, retaining AST encounter order."""
    facts = tree.get("widgets")
    if tree["errors"] or not facts or facts.get("unknownRetirement", facts["all"]):
        return {}
    return dict(core.live_parents(tree, _candidates(fields), dimensions or {}, include_names))


def _candidates(fields):
    return [(path, shape(path), kind) for path, kind in fields.items()
            if kind in ("Control", "Dialog")]


def raw_kinds(tree, owners, dimensions, handoffs=None, builders=(), wait_sites=None, stock_anchors=()):
    """Verify all allocation sites before installing a handoff in source."""
    if not owners:
        return
    from ..analysis.fixed_meters import fixed_links, linked_graph
    facts = tree.get("widgets") or {}
    graph = linked_graph(facts, owners, dimensions)
    fixed = fixed_links(facts, owners, dimensions, graph)
    for path, native, slots in graph.writers(
            facts, set(builders), set(stock_anchors), fixed, wait_sites or {}):
        if slots is None or (handoffs is not None and handoffs.bind(path, slots, owners[path])):
            yield path, native


def split_indexed_children(tree, owners, kinds, builders, alternatives, report):
    """Apply edits only after every projected constructor has been analysed."""
    if not owners or not builders:
        return
    discard, untyped, trimmed, notes = core.split_children(
        tree_analysis(), tree.get("widgets") or {}, list(owners.items()), kinds, builders, alternatives)
    for path in discard:
        del owners[path]
    for path in untyped:
        kinds.pop(path, None)
    builders.update(trimmed)
    report.extend(notes)


def guarded_children(tree, fields, dimensions, builders, alternatives, owners, raw, report, source="", include_names=()):
    """Keep dynamic cursor guesses outside the static graph until the writer pass agrees."""
    from ..analysis.cursor_flow import linked_widgets
    from .dialogs import retains_dialog

    facts = tree.get("widgets") or {}
    if (not builders or tree["errors"] or not facts.get("cursorCandidates")
            or facts.get("unknownRetirement", facts["all"])):
        return
    proposed = dict(core.cursor_parents(
        tree, _candidates(fields), dimensions or {}, include_names,
        (owners, set(builders), retains_dialog(source, tree))))
    if not proposed:
        return
    linked = linked_widgets(facts, include_names, guarded={shape(path) for path in proposed})
    kinds = dict(raw_kinds(dict(tree, widgets=linked), proposed, dimensions, builders=builders))
    claims, notes = core.guarded_children(linked, list(proposed.items()), kinds, builders, alternatives)
    for path, parent, native in claims:
        owners[path] = parent
        raw[path] = native
    report.extend(notes)


def emit(source, fields, exclude, report, lines, rows, raw, builders, alternatives,
         handoffs=None, aliases=None, wait_sites=None, stock_anchors=(), include_names=(), library_graph=None, cursor_tree=None):
    """Never claim a field already handled by a specialized restore route."""
    if not fields or "DialogControl" not in source:
        return {}
    dimensions = {p: loops for p, _, loops in rows}
    from ..analysis.cursor_flow import linked_widgets
    original = tree = cursor_tree or index(source)
    if tree.get("widgets") and not tree["errors"]:
        tree = dict(tree, widgets=linked_widgets(tree["widgets"], include_names))
    owners = resolve(tree, {p:t for p,t in fields.items() if p not in exclude}, dimensions, include_names)
    raw.update(raw_kinds(tree, owners, dimensions, handoffs, builders, wait_sites, stock_anchors))
    from .cell_ranges import candidates as cell_candidates, selector, bind_ranges
    mixed = dict(cell_candidates(tree, owners, dimensions, raw))
    raw.update({path: selector(path)+"(i0)" for path in mixed})
    facts = tree.get("widgets") or {}
    retained = dict(core.retained_labels(facts, owners, set(builders), include_names, report)
                    if facts.get("retainedLabels") else ())
    raw.update(dict.fromkeys(retained, "c_triggerControlTypeLabel"))
    split_indexed_children(tree, owners, raw, builders, alternatives, report)
    report.extend(note for field, note in retained.items() if field in raw)
    guarded_children(original, {p:t for p,t in fields.items() if p not in exclude}, dimensions,
                     builders, alternatives, owners, raw, report, source, include_names)
    if library_graph is not None:
        from ..analysis.cursor_dependencies import describe
        describe(tree.get("widgets", {}), library_graph, report)
        from ..analysis.dialog_roots import describe as describe_roots
        describe_roots(source, tree.get("widgets", {}), library_graph, report)
    if tree.get("widgets", {}).get("branchFactories"):
        from .branch_factories import bind_branches
        bind_branches(tree, fields, exclude, builders, dimensions, owners, raw, report, include_names)
    if owners:
        bind_ranges(mixed, raw, lines, report)
        from .selections import linked_constructors
        linked_constructors(tree, owners, dimensions, raw, aliases or {}, builders)
        lines.append(galaxy("LiveOwner"))
        for path, parent in sorted(owners.items()):
            report.append(f"LiveOwnerCheck\tControl\t{path}\t{parent}")
        for path, kind in sorted(raw.items()):
            report.append(f"LiveControl48\tControl\t{path}\t{owners[path]}\t{kind}")
    return owners
