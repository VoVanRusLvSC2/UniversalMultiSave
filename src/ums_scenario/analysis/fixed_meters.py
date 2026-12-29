"""Prove a single literal progress cell and its scalar layout neighbors."""

from ..native import core
from ..source import shape

METER = "c_triggerControlTypeProgressBar"
ART = frozenset(core.METER_ART)


def meter_effects(makers, writes, events, escapes, baseline):
    return core.meter_contract("fixed", makers, writes, bool(events), bool(escapes), baseline)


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
