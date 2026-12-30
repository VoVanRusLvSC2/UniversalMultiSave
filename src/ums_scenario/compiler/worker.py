"""Publish a handler or a complete family of resumable workers."""

import json

from ..analysis.call_graph import current_effects
from ..frontend.recovery_ast import _analysis
from ..native import core


def wait_worker(
    name, body, owner, code="", film=False, *, readers=None, shape_inputs=None,
    markers=(), timed_markers=(), staging=None, staged_bindings=None, control_locals=(),
    control_slots=None, overlays=None, frame_controls=None, inferred_slots=None,
    screen_plans=None, children=None, allow_doodads=True,
):
    """Publish bindings only after the native compiler validates the handler."""
    from .entry import event_catalog
    from .lifetimes import timed_models
    from .pending_ui import scope

    flat, sites, batch = core.compile_frame(
        _analysis(), current_effects(), event_catalog, name, scope(code), body, dict(
            owner=owner, registry=frame_controls, controls=set(control_locals),
            readers=None if readers is None else set(readers), shapes=shape_inputs or {},
            bind=control_slots is not None, staging=staging is not None, film=bool(film),
            markers=set(markers), timed_markers=set(timed_markers),
            screens=screen_plans is not None, overlays=overlays is not None,
            timed=timed_models(), allow_doodads=allow_doodads,
            children=None if children is None else (*children, allow_doodads),
        )
    )
    primary, recursive, receipts = batch
    publish_details(receipts, staging=staging, staged_bindings=staged_bindings,
                    control_slots=control_slots, overlays=overlays,
                    inferred_slots=inferred_slots, screen_plans=screen_plans)
    if children is None:
        (_, _, script, count, widths), = primary
        return script, count, dict(widths)
    return flat, sites, {
        name: (slot, name, script, count, dict(widths), "")
        for slot, name, script, count, widths in recursive
    }


def publish_stages(receipts, staging, bindings):
    """Adapt validated frame destinations to the editor's persistent field index."""
    from .pending_ui import StageCase

    for slot, handle, targets, profile, fields, cases in receipts.staging():
        destinations = dict(targets)
        stages = [StageCase(step, child, ctor, guards, tuple(indices))
                  for step, child, ctor, guards, indices in cases] if destinations else []
        if staging is not None:
            staging.pop(slot, None)
            if destinations:
                staging[slot] = stages
        if bindings is not None:
            edges = tuple(destinations.values())
            if profile:
                edges += ((profile, "profile"),)
            bindings[slot] = (handle, edges)
            if destinations and hasattr(bindings, "record"):
                bindings.record(slot, destinations, fields, stages)


def publish_details(receipts, *, staging, staged_bindings, overlays, inferred_slots,
                    screen_plans, control_slots=None, allow_doodads=True):
    """Compatibility projection for individual workers outside expand_waits."""
    slots = receipts.slots()
    pending = {slot: (json.loads(overlay[0]), overlay[1])
               for slot, *_, overlay in slots if overlay}
    if pending:
        overlays.update(pending)
    if staging is not None:
        publish_stages(receipts, staging, staged_bindings)
    for slot, explicit, inferred, steps, screen, _ in slots:
        if screen:
            screen_plans[slot] = screen
        if control_slots is not None:
            control_slots.extend(explicit)
        if inferred_slots is not None:
            inferred_slots[slot] = inferred
            if hasattr(inferred_slots, "record_steps"):
                inferred_slots.record_steps(slot, steps)


def publish_family(compiled, workers, recursive, evidence, live_controls=None):
    """Keep receipts native until the full dispatcher has passed verification."""
    bodies, receipts = compiled
    if "receipts" in evidence:
        evidence["receipts"].append(receipts)
        evidence["bodies"].append(bodies)
        return
    primary, children = bodies.take()
    explicit = []
    publish_details(receipts, control_slots=explicit, **evidence)
    if live_controls is not None:
        for owner, _, cell in explicit:
            live_controls.setdefault(cell, set()).add(owner)
    for owner, name, worker, count, widths in primary:
        workers[owner] = (name, worker, count, dict(widths))
    for owner, name, worker, count, widths in children:
        recursive[name] = (owner, name, worker, count, dict(widths), "")
