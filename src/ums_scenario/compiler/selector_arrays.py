"""Apply verified selector families to the mutable Expanded compilation graph."""
from .ui_candidates import Origin, slots as candidate_slots
from ..frontend.recovery_ast import index
from ..native import core
from ..verification.staged_children import staged_edges


def bind(source, rows, scripts, triggers, children, graph, report, unavailable):
    tree = index(source)
    facts = tree.get("widgets") or {}
    if tree["errors"] or not facts.get("selectorArrays"):
        return
    fields = [(p, dims) for p, kind, dims in rows if kind == "Control" and p not in unavailable]
    owners = {p: child[0] for p, child in children.items()}
    edits, evidence, plans, built = core.selector_plans(
        facts, report, fields, (owners, triggers, staged_edges(scripts.staged_bindings)),
        set(candidate_slots(report, Origin.REBUILD_CHILD)), set(scripts.include_names))
    graph.selectors.update({p: (tuple(dims), tuple(targets)) for p, (dims, targets) in plans.items()})
    graph.built.update(built)
    for i, change in edits:
        report[i] = change
    report.extend(evidence)


render = core.selector_recipe


def emit(plans, lines, checks, readback):
    bodies, guards, restores = core.emit_selectors(plans)
    lines.extend(bodies)
    checks.extend(guards)
    readback.extend(restores)


def bind_windows(candidates, graph, builders, private, children, rows, scripts, report, lines, closed=None):
    families = [(parent, members, list(map(tuple, borrows)))
                for parent, (members, borrows) in candidates.items()]
    edits, notes, code, windows = core.selector_windows(
        report, candidate_slots(report, Origin.BUILDER), [p for p, _, _ in rows],
        (graph.built, graph.selectors),
        (set(builders), set(private), set(children), set(getattr(scripts, "include_names", ()))),
        families, list((closed or {}).items()))
    for parent, members in windows:
        private.add(parent)
        graph.private_windows[parent] = tuple(members)
    for i, change in edits:
        report[i] = change
    report.extend(notes)
    lines.extend(code)
