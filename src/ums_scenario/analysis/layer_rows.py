"""Adapt the publication registry and effect evidence for the native layer planner."""
from typing import NamedTuple

from ..native import core


class LayerSlots(NamedTuple):
    # Both vectors are part of the UMS12 schema, including the record name.
    columns: tuple
    order: tuple


def layered_rows(tree, families, dimensions, observed, counts, result, repairs):
    from ..frontend.recovery_ast import index
    from .object_registry import ObjectRegistry
    from .registered_effects import isolated_effects, isolated_windows

    facts = tree["widgets"]
    registry = ObjectRegistry(facts)
    pointers = {}
    effects = isolated_effects(facts, [], pointers)
    windows = isolated_windows(facts, [])
    core.layer_families(
        families, dimensions, observed, counts, result, repairs,
        registry._native, registry.effects, effects, windows, pointers, LayerSlots, index,
    )
