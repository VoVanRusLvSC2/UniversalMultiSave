"""Typed UI handles for one Recovery tree after applying its escape policy."""
from ..native import core


def handle_dimensions(tree, candidates):
    return core.widget_dimensions(tree, candidates, False)[0]


def record_handles(leaves):
    return [path for path, dims in leaves if "." in path and not dims and "[" not in path]


def map_records(tree, candidates):
    # The map only needs scalar names. Avoid evaluating unrelated array bounds.
    return list(core.widget_dimensions(tree, candidates, True)[0])


def list_siblings(tree, outside):
    """Keep only complete private arrays of named controls next to lists."""
    from collections import Counter
    facts = tree["widgets"]
    if tree["errors"] or not facts["registeredLists"]:
        return {}
    counts = Counter(path for path, _, _ in facts["registrations"])
    sites = {(path, pos) for path, kind, pos in facts["registrations"] if kind == "Control"}
    literals = []
    for path, slot, pos in facts["literalSlots"]:
        if (path.endswith("[]") and "." in path and path.split(".", 1)[0] not in outside
                and (path, pos) in sites):
            sites.remove((path, pos))
            literals.append((path, slot, pos))
    dims = handle_dimensions(tree, {row[0] for row in literals})
    cells = core.fixed_widget_slots({"literalSlots": literals}, dims, counts, {})
    return {path: sorted(slots) for path, slots in cells.items()}
