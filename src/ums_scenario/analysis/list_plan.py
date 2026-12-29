"""List constructors and their localized row journals share one cursor proof."""
from collections import Counter

TYPES = frozenset({"c_triggerControlTypeListBox", "c_triggerControlTypePulldown"})


def list_prefixes(tree, candidates, outside):
    """Remove only proven row writes from the replay view, never from map logic."""
    facts = tree.get("widgets") or {}
    counts = Counter(name for name, _, _ in facts.get("registrations", ()))
    prefixes = {}
    for site, kind, symbols, labels, selected, *offset in facts.get("registeredLists", ()):
        field = facts["widgetOwners"][site][0]
        if (kind in TYPES and offset and offset[0] and field in candidates and counts[field]==1
                and field.split(".")[0] not in outside and not any(symbol in outside for symbol in symbols)):
            prefixes[field] = [*labels, *([str(selected)] if selected else [])][:offset[0]]
    return prefixes
