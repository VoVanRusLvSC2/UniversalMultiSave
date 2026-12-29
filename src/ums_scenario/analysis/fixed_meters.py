"""Prove a single literal progress cell and its scalar layout neighbors."""

from ..native import core
from ..source import shape

METER = "c_triggerControlTypeProgressBar"
ART = {"libNtve_gf_SetDialogItem"+op for op in ("FillColor","Image","Color")}
REQUIRED = {"DialogControlSetPositionRelative", "DialogControlSetSize"} | {
    "libNtve_gf_SetDialogItem"+op for op in ("MinimumValue","MaximumValue","CurrentValue")}


def meter_effects(makers, writes, events, escapes, baseline):
    return (makers == ["DialogControlCreate"] and not events and not escapes
            and REQUIRED <= set(writes) <= REQUIRED | ART | {"DialogControlSetVisible"}
            and ART <= set(baseline) and ART <= set(writes))


def linked_graph(facts, owners, dimensions):
    paths = {shape(path): path for path in owners}
    return core.LinkedControls(facts, owners, paths, dimensions)


def fixed_links(facts, owners, dimensions, graph=None):
    """Match both sides of each edge to one allocation in the same window."""
    edges = facts.get("fixedLinks", ())
    if not edges:
        return {}
    if graph is None:
        graph = linked_graph(facts, owners, dimensions)
    eligible = {field for field, *args in facts.get("controlEffects", ()) if meter_effects(*args)}
    return graph.fixed(eligible, edges)
