"""Certify a field only if every observed use has a rollback strategy."""
from ..frontend.recovery_ast import index
from ..native import core

from ..analysis.cursor_flow import linked_widgets
from ..analysis.control_plan import covered_operations


def verified_routes(report, *, projected_only=False):
    return core.verified_routes(report, projected_only)


def unresolved_uses(graph, path, escapes):
    return core.unresolved_uses(graph.delayed_clicks, path, list(escapes))


def describe(source, report, graph, raw, displaced, includes, panels=None, *, cursor_tree=None):
    if not graph.edges:
        return
    widgets = linked_widgets((cursor_tree or index(source))["widgets"], includes)
    graph.bind_layout(widgets)
    from ..compiler.layout_groups import candidates, bind
    groups = candidates(widgets, graph, displaced, includes)
    if groups:
        # A parent or a child may still fail its property/event audit. Test
        # the complete group before publishing any of its dependencies.
        from copy import deepcopy
        trial = deepcopy(graph)
        for host, items in groups.items():
            trial.anchors.update({item:{host} for item in items})
        _project(widgets, report.copy(), trial, raw, displaced, includes, panels)
        groups = {host:items for host,items in groups.items()
                  if all(name in trial.profiles for name in (*items,host))}
        for host, items in groups.items():
            graph.anchors.update({item:{host} for item in items})
    _project(widgets, report, graph, raw, displaced, includes, panels)
    bind(groups, graph, report)


def _project(widgets, report, graph, raw, displaced, includes, panels):
    """Apply the native plan to either a private layout trial or the final graph."""
    replacements, details, samples, hosts, anchors, profiles = core.project_controls(
        widgets, report, graph, raw, displaced, includes, panels or {})
    for index, row in replacements:
        report[index] = row
    report.extend(details)
    graph.samples.update(samples)
    graph.panel_routes.update(hosts)
    graph.named_anchors.update(anchors)
    graph.profiles.update(profiles)


def built_controls(source, report, graph, raw, children, includes, staged=None, triggers=None, rows=(), ui_excluded=(), retained=None, scroll=None, cursor_tree=None):
    """Reuse the stock journal for children allocated inside a parent builder.

    A scalar child uses a Child tag. Projected cells use the Raw48 codec and
    reuse any ID published by the builder before attempting native creation.
    """
    guards = core.builder_guards(report, raw)
    if guards is None and not children:
        return
    facts = linked_widgets((cursor_tree or index(source))["widgets"], includes, guarded=guards or set())
    from .staged_children import staged_edges, pending_slots
    import json
    pending_slots(source, facts, report)
    # Keep the original localized data for the emitter. Rust returns the
    # index of the exact constructor it certified, never a name lookup.
    sites = facts.get("registeredLists", ())
    def encode(data):
        return json.dumps(data, separators=(",", ":"))
    lists = []
    for i, kind, symbols, labels, selected, *position in sites:
        layout, writers = (position[1:] + [None, None])[:2]
        lists.append((i, kind, symbols, labels, selected, position[0] if position else 0,
                      encode(layout) if layout else None, encode(writers) if writers else None))
    data = dict(
        raw=raw, children={p: item[0] for p, item in children.items()}, external=includes,
        excluded=ui_excluded, fields={p: [(var, str(size)) for var, size in dims] for p, _, dims in rows if dims},
        retained={(parent, path) for parent, item in (retained or {}).items() for path in item[2]},
        edges=staged_edges(staged or {}) if triggers else [], triggers=triggers or {},
        scroll={p: list(map(str, v)) for p,v in (scroll or {}).items()}, lists=lists,
    )
    edits, records, built, grids, anchors, inherited, samples, journals, scrolling = (
        core.builder_controls(report, graph, facts, data))
    for i, value in edits:
        report[i] = value
    report.extend(records)
    graph.built.update(built)
    graph.grid_anchors.update(grids)
    graph.builder_anchors.update(anchors)
    graph.inherited_labels.update(inherited)
    graph.samples.update(samples)
    for path, index_ in journals.items():
        _, kind, _, labels, selected, *position = sites[index_]
        graph.builder_lists[path] = (kind, position[0] if position else 0, selected, encode(labels), *position[1:])
    graph.scroll_labels.update({p: scroll[p] for p in scrolling})
