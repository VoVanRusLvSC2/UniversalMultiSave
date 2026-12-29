"""Compile one handler to a resumable worker. Map-wide dispatch lives in waits."""

from ..analysis.call_graph import current_effects
import json
from ..source import fields
from ..native import core
from ..frontend.recovery_ast import _analysis


MAX_WORKER_BYTES = core.MAX_WORKER_BYTES


def timer_context(actions, code):
    """Save matches for a timer array as bits, never the transient event handle."""
    widths = {
        path: int(dims[0][1])
        for path, kind, dims in fields(code)
        if kind == "timer" and len(dims) == 1
    }
    return core.timer_context(actions, widths)


def wait_worker(name, body, owner, code="", film=False, *, readers=None, shape_inputs=None, markers=(), timed_markers=(), staging=None, staged_bindings=None, control_locals=(), control_slots=None, overlays=None, frame_controls=None, inferred_slots=None, screen_plans=None):
    """Publish bindings only after the native compiler validates the handler."""
    from .entry import event_catalog
    from .lifetimes import timed_models
    from .pending_ui import StageCase, scope

    (worker, count, sizes, fields, targets, profile_label, cases, explicit,
     inferred, steps, screen, overlay) = core.compile_frame(
        _analysis(), current_effects(), event_catalog, name, scope(code), body, dict(
            owner=owner, registry=frame_controls, controls=set(control_locals),
            readers=None if readers is None else set(readers), shapes=shape_inputs or {},
            bind=control_slots is not None, staging=staging is not None, film=bool(film),
            markers=set(markers), timed_markers=set(timed_markers),
            screens=screen_plans is not None, overlays=overlays is not None,
            timed=timed_models(),
        )
    )
    if screen:
        screen_plans[owner] = screen
    destinations = dict(targets)
    if staging is not None:
        staging.pop(owner, None)
        if destinations:
            staging[owner] = [StageCase(step, child, ctor, guards, tuple(indices))
                              for step, child, ctor, guards, indices in cases]
    if staged_bindings is not None and staging is not None:
        edges = tuple(destinations.values())
        if profile_label:
            edges += ((profile_label, "profile"),)
        staged_bindings[owner]=(name,edges)
        if destinations and hasattr(staged_bindings, "record"):
            staged_bindings.record(owner, destinations, fields, staging.get(owner, ()))
    if overlay:
        from .overlay import bind_overlay
        worker = bind_overlay(worker, owner, fields, json.loads(overlay)[1], overlays)
    if control_slots is not None:
        control_slots.extend(explicit)
    if inferred_slots is not None:
        inferred_slots[owner] = inferred
        if hasattr(inferred_slots, "record_steps"):
            inferred_slots.record_steps(owner, steps)
    return worker, count, dict(sizes)
