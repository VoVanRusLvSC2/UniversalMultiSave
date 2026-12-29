"""Project Recovery facts into Rust and attach validated label factories."""
from .ui_candidates import Origin, slots as candidate_slots
from ..native import core
from .shared_ui import Families


def dispatched(tree, startup, permanent, excluded):
    edges = [tuple(edge) for edge in tree.get("startupEdges", ())]
    return core.startup_dispatch(edges, set(startup), dict(permanent), set(excluded))


def bind(tree, shared, recipes, builders, children, rows, report, startup, excluded,
         source="", projections=None):
    groups = tree.get("activeCaptions")
    if not groups or not tree.get("sharedStartup"):
        return recipes
    facts = tree["widgets"]
    if facts.get("unknownRetirement", facts["all"]) or facts.get("opaqueRetirement"):
        return recipes
    from .dialogs import retains_dialog
    retained = bool(source and "UMSL47_HideDialog" not in excluded and retains_dialog(source, tree))
    pending = set(candidate_slots(report, Origin.BUILDER))
    windows = [(name, count, writes, escape, builders[name])
               for name, count, writes, _, escape in facts["windowEffects"]
               if name in builders and name in pending]
    anchors = {anchor: children[anchor][0] for _, anchor, *_ in groups if anchor in children}
    notes = set(report)
    widths = {path: int(dims[0][1]) for path, kind, dims in rows
              if kind == "Control" and len(dims) == 1 and str(dims[0][1]).isdigit()
              and f"Partial\tControl\t{path}\tExisting control" in notes}
    families = [
        (parent, anchor, fn, suffix, [(name, list(map(tuple, setters))) for name, setters in labels])
        for parent, anchor, fn, suffix, labels in groups
    ]
    plans = core.active_caption_plans(
        families, windows, anchors, widths,
        (set(startup), set(excluded), retained, set(shared), pending),
    )
    for parent, anchor, trimmed, labels, diagnostics in plans:
        if not recipes:
            recipes = Families()
        previous = builders[parent]
        builders[parent] = trimmed
        # The original interval covers the removed label. Update its projection
        # as well so no later pass can recreate the same control twice.
        if projections is not None:
            site = projections.get(parent)
            if site and site[0] == previous:
                projections[parent] = (trimmed, site[1], site[2])
        for path, body, dependency in labels:
            shared[path] = "Control"
            recipes[path] = body, dependency, 0
            recipes.attached[path] = (parent, anchor)
            recipes.active_captions.add(path)
            recipes.seat_captions.add(path)
            recipes.owner_checks.add(path)
        report.extend(diagnostics)
    return recipes
