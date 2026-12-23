"""Match external UI declarations with their constructor and parent lifetimes."""
from collections import Counter, defaultdict


def persistent_widgets(library, consumer):
    if library["errors"] or consumer["errors"]:
        return {}
    facts = library.get("widgets")
    caller = consumer.get("widgets", {})
    if not facts or facts["all"] or facts["late"] or caller.get("late"):
        return {}
    # Only the map-wide reset has a retirement adapter. Opaque destruction,
    # including via a local alias, cannot be ruled out by looking at names.
    if any(fn in {"DialogDestroy", "DialogControlDestroy", "DialogControlDestroyAll"}
           for _, _, _, fn, _ in consumer["calls"]):
        return {}
    if any(fn == "DialogControlDestroy" for _, _, _, fn, _ in library["calls"]):
        return {}
    sites = Counter(name for name, *_ in facts["registrations"])
    bad = set(facts["invalidWrites"]) | set(caller.get("invalidWrites", ()))
    bad.update(name for name, *_ in caller.get("registrations", ()))
    bad.update(library.get("wholeRecords", ()))
    bad.update(consumer.get("wholeRecords", ()))
    origins = defaultdict(list)
    for name, kind, parent in facts["widgetOwners"]:
        origins[name].append((kind, parent))

    def proven(name):
        return (name not in bad and name.split(".")[0] not in bad
                and "?" not in name and len(origins[name]) == sites[name]
                and all("?" not in parent for _, parent in origins[name]))

    dialogs = {name: {p for _, p in rows} for name, rows in origins.items()
               if proven(name) and all(t == "Dialog" and p.startswith("#") for t, p in rows)}
    retired = set()
    for name in facts["destroyed"]:
        if name not in dialogs:
            return {}
        retired.update(dialogs[name])
    result = {name: "Dialog" for name, ids in dialogs.items() if not retired.intersection(ids)}
    for name, rows in origins.items():
        if proven(name) and all(kind == "Control" and
                               (parent in result and result[parent] == "Dialog" or
                                parent.startswith("#") and parent not in retired)
                               for kind, parent in rows):
            result[name] = "Control"
    return result
