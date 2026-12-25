"""Require complete, acyclic ownership before deferring window placement."""
from collections import Counter


def _discard(families, rejected, edges):
    # Reject the entire connected component. Rebuilding one end alone
    # would leave the other end pointing at a retired native ID.
    adjacent = {}
    for child, parent in edges:
        adjacent.setdefault(child, set()).add(parent)
        adjacent.setdefault(parent, set()).add(child)
    pending = list(rejected)
    while pending:
        for peer in adjacent.get(pending.pop(), ()):
            if peer not in rejected:
                rejected.add(peer)
                pending.append(peer)
    for name in rejected:
        family = families.pop(name, None)
        if family and not family[0]:
            for member in family[2]:
                families.pop(member, None)


def retain_complete_links(families, anchors, edges, links):
    uses = Counter(parent for _, parent in edges)
    rejected = {key for key, count in anchors.items() if uses[key] != count}
    for child, parent in edges:
        if child in links or "[" in child:
            rejected.add(child)
        links[child] = parent
        for key in (child, parent):
            if key not in families or families[key][0]:
                rejected.add(key)
    done = set()
    for start in links:
        seen = set()
        key = start
        while key in links and key not in done:
            if key in seen:
                rejected.add(key)
                break
            seen.add(key)
            key = links[key]
        done.update(seen)
    _discard(families, rejected, edges)
    for child in rejected:
        links.pop(child, None)


def reject_conflicts(families, links, guards):
    rejected = {name for name in links.keys() | set(links.values())
                if any(guards.get(member, name) != name for member in families[name][2])}
    _discard(families, rejected, links.items())
