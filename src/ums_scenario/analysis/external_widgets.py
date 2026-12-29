"""Match external UI declarations with their constructor and parent lifetimes."""
from ..native import core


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
    sites = [name for name, *_ in facts["registrations"]]
    bad = set(facts["invalidWrites"]) | set(caller.get("invalidWrites", ()))
    bad.update(name for name, *_ in caller.get("registrations", ()))
    bad.update(library.get("wholeRecords", ()))
    bad.update(consumer.get("wholeRecords", ()))
    return core.library_widgets(
        list(map(tuple, facts["widgetOwners"])), sites, bad, set(facts["destroyed"])
    )


def retirement_reasons(tree, header, body, library):
    """Report concrete destroy sites, including aliases of the same constructor."""
    facts = tree.get("widgets") or {}
    if tree.get("errors") or not facts.get("widgetRetirements"):
        return {}
    return core.library_retirements(
        list(map(tuple, facts["widgetOwners"])), list(map(tuple, facts["widgetRetirements"])),
        header, body, library,
    )
