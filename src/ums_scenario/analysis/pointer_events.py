"""One subscription set per UI callback, separate from comparison counts."""
from collections import defaultdict

POINTER_EVENTS = frozenset({"Click", "MouseEnter", "MouseExit"})


def signature(events):
    """The order of distinct event kinds has no effect on a single dispatch."""
    kinds = set(events)
    if not kinds or len(kinds) != len(events) or not kinds <= POINTER_EVENTS:
        return None
    return "+".join(sorted(kinds))


def wildcard_subscriptions(facts):
    """Reject partial proofs when another registration targets a specific ID.

    The Recovery walker counts all registrations on the owner, but exposes
    event names only for supported any-player, any-control subscriptions.
    A concrete ID would still point to the old generation after replacement.
    """
    totals = dict(facts.get("subscriptionCounts", ()))
    groups = defaultdict(list)
    for owner, event in facts.get("pointerListeners", ()):
        groups[owner].append(event)
    return {owner: key for owner, events in groups.items()
            if totals.get(owner) == len(events) and (key := signature(events))}
