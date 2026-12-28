"""List constructors and their localized row journals share one cursor proof."""
from collections import Counter
import json

TYPES = frozenset({"c_triggerControlTypeListBox", "c_triggerControlTypePulldown"})
REQUIRED = frozenset({"DialogControlSetSize", "DialogControlSetPosition", "DialogControlAddItem"})
ALLOWED = REQUIRED | {"DialogControlSelectItem", "DialogControlSetVisible", "DialogControlGetSelectedItem"}
DYNAMIC = ALLOWED | {"DialogControlRemoveAllItems"}


def write_list_proof(report, field, placement, writers=None):
    """Both scalar and builder routes use the same archive contract."""
    for tag, data in (("ListLayout50", placement), ("ListWriters50", writers)):
        if data:
            payload = json.dumps(data, separators=(",",":"))
            report.append(f"{tag}\tControl\t{field}\t{payload}")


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


def builder_lists(facts, uses, children, includes):
    """Limit this route to one scalar writer and no event or handle escapes."""
    sites = facts["widgetOwners"]
    counts = Counter(name for name, _, _ in sites)
    bound = {}
    for i, kind, symbols, labels, selected, *position in facts.get("registeredLists", ()):
        name, role, owner = sites[i]
        if (role!="Control" or owner=="?" or name not in children or kind not in TYPES
                or "[" in name or counts[name]!=1 or name not in uses or (not labels and len(position)!=3)
                or name in facts.get("invalidWrites", ()) or any(fn in includes for fn in symbols)):
            continue
        makers, writes, events, escapes, _ = uses[name]
        if (makers==["DialogControlCreate"] and not events and not escapes
                and REQUIRED <= set(writes) <= (ALLOWED if labels else DYNAMIC)):
            bound[name] = (kind, position[0] if position else 0, selected, json.dumps(labels,separators=(",",":")), *position[1:])
    return bound
