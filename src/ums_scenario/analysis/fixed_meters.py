"""Prove a single literal progress cell and its scalar layout neighbors."""
from collections import Counter

from ..source import shape

METER = "c_triggerControlTypeProgressBar"
ART = {"libNtve_gf_SetDialogItem"+op for op in ("FillColor","Image","Color")}
REQUIRED = {"DialogControlSetPositionRelative", "DialogControlSetSize"} | {
    "libNtve_gf_SetDialogItem"+op for op in ("MinimumValue","MaximumValue","CurrentValue")}


def meter_effects(makers, writes, events, escapes, baseline):
    return (makers == ["DialogControlCreate"] and not events and not escapes
            and REQUIRED <= set(writes) <= REQUIRED | ART | {"DialogControlSetVisible"}
            and ART <= set(baseline) and ART <= set(writes))


def fixed_links(facts, owners, dimensions):
    """Match both sides of each edge to one allocation in the same window."""
    sites = facts.get("widgetOwners", ())
    paths = {shape(path): path for path in owners}
    counts = Counter(name for name, kind, _ in sites if kind=="Control")
    effects = {name:args for name,*args in facts.get("controlEffects", ())}
    meters = {}
    for site, kind, axes, (_, copies) in facts.get("linkedControls", ()):
        field = sites[site][0]
        if (kind!=METER or copies or not axes or len(axes)!=1 or not axes[0].isdecimal()
                or field not in effects or not meter_effects(*effects[field])):
            continue
        path = paths.get(field)
        dims = dimensions.get(path)
        if (not path or not dims or len(dims)!=1 or dims[0][0]!="i0" or
                not str(dims[0][1]).isdecimal() or int(axes[0])>=int(dims[0][1])):
            continue
        meters[field] = axes[0]
    links = {}
    for site, target, literal in facts.get("fixedLinks", ()):
        child = sites[site][0]
        if counts[child]!=1 or counts[target]!=1 or child not in paths or target not in paths:
            continue
        meter, scalar = (child,target) if child in meters else (target,child)
        if (meters.get(meter)!=literal or dimensions.get(paths[scalar]) or
                owners[paths[child]]!=owners[paths[target]]):
            continue
        links[site,target] = paths[meter], int(literal)
    return links
