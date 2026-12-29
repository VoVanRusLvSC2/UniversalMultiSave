"""Adapt emitted worker edges and original Recovery facts to the native verifier."""
from ..native import core


def staged_edges(staged):
    frames = getattr(staged, "frames", {})
    return [(path, str(owner), trigger, str(step))
             for owner, (trigger, destinations) in staged.items()
             for (path, child), step in zip(destinations, frames.get(owner, ((), {}))[0])
             if child]


def staged_children(facts, children, staged, triggers, uses, kinds):
    frames = getattr(staged, "frames", {})
    if not frames or not triggers:
        return {}
    candidates = facts.get("stagedControls", ())
    rows = [(i, callback, parent, effect[0], effect[1])
            for i, (callback, parent, effect) in enumerate(candidates) if not effect[4]]
    edges = staged_edges(staged)
    parents = {path: child[0] for path, child in children.items()}
    routes = {}
    for i, native, route in core.staged_routes(rows, edges, parents, triggers, set(uses) | set(kinds)):
        path, *effect = candidates[i][2]
        kinds[path] = {native}
        uses[path] = tuple(effect)
        routes[path] = route
    return routes


def verify_staged(words, ends, rows, built):
    from .private_windows import verify as verify_private
    verify_private(words, ends, rows)
    owners = {(child, parent, native) for _, _, child, parent, native, codec, _ in built
              if codec == "Child"}
    core.verify_staged_children(words, rows, owners)


def pending_slots(source, facts, report):
    """Report known cells independently of whether a cursor handoff is proven."""
    if facts.get("pendingControlSlots"):
        report.extend(core.pending_slots(source, facts, report))
