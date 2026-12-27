"""Report unclaimed LastCreated reads separately from trusted object sites.

The Recovery walker has already recorded the predecessor and the call on
the other side of a Wait. Grouping these facts never licenses a constructor.
"""
from bisect import bisect_right
from collections import defaultdict


def unresolved_reads(facts, source):
    reads = facts.get("unprovenGetters", ())
    result = defaultdict(list)
    if not reads:
        return result
    # Offsets were normalized to Python indices when the AST was imported.
    # Scan only once even on generated libraries with thousands of getters.
    breaks = [i for i,c in enumerate(source) if c=="\n"] if source else []
    for name, role, offset, previous, before_wait in reads:
        item = {"offset": offset, "previous": previous, "before_wait": before_wait}
        if source and 0 <= offset < len(source):
            item["line"] = 1 + bisect_right(breaks, offset)
        result[role, name].append(item)
    return result


def unclaimed_sites(facts):
    """Candidates by site index. A cursor can have several conditional routes."""
    labels = defaultdict(set)
    for route in ("linkedControls", "registeredLists", "registeredEdits"):
        for i, *_ in facts.get(route, ()):
            labels[i].add(route)
    for route in ("dispatchControls", "flowControls"):
        for (i, *_), _ in facts.get(route, ()):
            labels[i].add(route)
    return labels
