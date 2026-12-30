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
            timed=timed_models(),
            children=None if children is None else (*children, allow_doodads),
        )
    )
    if children is None:
        batch = [(slot, target, None, data) for slot, target, _, data in batch]
    published = publish_batch(
        batch, staging=staging, staged_bindings=staged_bindings, control_slots=control_slots,
        overlays=overlays, inferred_slots=inferred_slots, screen_plans=screen_plans,
        allow_doodads=allow_doodads,
    )
    if children is None:
        (_, _, _, script, count, widths), = published
        return script, count, widths
    return flat, sites, {
        name: (slot, name, prefix + script, count, widths, "")
        for slot, name, prefix, script, count, widths in published
    }


def publish_batch(batch, *, staging, staged_bindings, overlays, inferred_slots,
                  screen_plans, allow_doodads, control_slots=None):
    """A missing prologue marks the parent. An empty prologue is still a child."""
    from .pending_ui import StageCase

    # Resolve every recipe before publishing any child to map-wide state.
    pending = {}
    ready = []
    for slot, target, prologue, data in batch:
        worker, count, sizes, fields, *evidence, overlay = data
        widths = dict(sizes)
        if not allow_doodads and widths.get("doodad"):
            raise ValueError("unresolved placed doodad")
        if overlay:
            recipe, cell = overlay
            pending[slot] = (json.loads(recipe), cell)
        ready.append((slot, target, prologue, worker, count, widths, fields, evidence))

    if pending:
        overlays.update(pending)
    published = []
    for slot, target, prologue, worker, count, widths, fields, evidence in ready:
        targets, profile_label, cases, explicit, inferred, steps, screen = evidence
        handle = target if prologue is None else f"uwMap[{slot}]"
        if screen:
            screen_plans[slot] = screen
        if staging is not None:
            staging.pop(slot, None)
            destinations = dict(targets)
            if destinations:
                staging[slot] = [StageCase(step, child, ctor, guards, tuple(indices))
                                 for step, child, ctor, guards, indices in cases]
            if staged_bindings is not None:
                edges = tuple(destinations.values())
                if profile_label:
                    edges += ((profile_label, "profile"),)
                staged_bindings[slot] = (handle, edges)
                if destinations and hasattr(staged_bindings, "record"):
                    staged_bindings.record(slot, destinations, fields, staging.get(slot, ()))
        if control_slots is not None:
            control_slots.extend(explicit)
        if inferred_slots is not None:
            inferred_slots[slot] = inferred
            if hasattr(inferred_slots, "record_steps"):
                inferred_slots.record_steps(slot, steps)
        published.append((slot, target, prologue, worker, count, widths))
    return published


def publish_family(compiled, workers, recursive, evidence, live_controls=None):
    """Expose the committed registration and editor batches to the remaining host passes."""
    explicit = []
    published = publish_batch(compiled, control_slots=explicit, **evidence)
    for owner, name, prefix, worker, count, widths in published:
        if prefix is None:
            workers[owner] = (name, worker, count, widths)
        else:
            recursive[name] = (owner, name, prefix + worker, count, widths, "")
    if live_controls is not None:
        for owner, _, cell in explicit:
            live_controls.setdefault(cell, set()).add(owner)
