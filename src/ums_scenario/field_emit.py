"""Emit field-transfer phases from resolved plans. No AST classification here."""

from .compiler.transfer_plan import FieldLayout, UiBindings, WorldBindings, EventBindings, FieldOutput
from .native import core


def slots(loops):
    """Count cells across all dimensions, including the scalar case."""
    count = 1
    for _, size in loops:
        count *= int(size)
    return count


def transfer(lines: list[str], plan: FieldLayout,
             ui: UiBindings,
             world: WorldBindings,
             events: EventBindings,
             output: FieldOutput):
    """Register handles, capture, restore values and prepare dependent objects."""
    probes = ([], [])
    if plan.expanded:
        from .analysis.catalog_targets import prime_plan
        probes = prime_plan(plan.source)
    return core.compile_transfer(plan, ui, world, events, output, lines, probes)
