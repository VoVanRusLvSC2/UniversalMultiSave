"""Compile one handler to a resumable worker. Map-wide dispatch lives in waits."""

from ..analysis.call_graph import current_effects
from ..films import instrument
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
    """Build a trigger worker without reevaluating original GUI conditions."""
    declarations, initial, actions, has_cursor = core.worker_section(body)
    from .marker_wait import marker_resume
    actions, marker_bound = marker_resume(actions, () if has_cursor else markers, timed_markers)
    series = marker_bound and "uwMarkerSerial" in actions and bool(timed_markers)
    marker_bound = marker_bound and not series
    from .screen_wait import bind as bind_screen_wait
    actions, screen_bound = bind_screen_wait(actions, code, screen_plans, owner)
    actions, _ = core.lower_timer_waits(actions, code)
    from .parked_parent import pin as pin_shared_parent
    actions, shared_parent = pin_shared_parent(actions, code, owner)
    effects = current_effects()
    ast = _analysis()
    inline, actions, parked, direct_timer = effects.lower_worker(ast, actions, body, bool(film))
    timer_init = []
    if "EventTimer(" in actions and not direct_timer:
        actions, timer_init = timer_context(actions, code)
    if film:
        actions = core.film_waits(instrument(actions), False)
    actions, initial = core.worker_initial(actions, initial, direct_timer)
    from .parked import constant_extents
    declarations = constant_extents(declarations, code)
    overlay = None
    if overlays is not None:
        from .overlay import lower_overlay
        actions, declarations, overlay = lower_overlay(actions, declarations, owner, code, initial)
    from .entry import event_catalog
    from .lifetimes import timed_models
    from .pending_ui import scope, StageCase
    from ..frontend.recovery_ast import verify_worker

    # Only a last-created value can require map-level constructor evidence.
    # A borrowed bank can introduce that read while the frame is lowered.
    context = scope(code) if code and (
        "LastCreated" in actions or ("bank" in declarations and "BankLastCreated" in code)
    ) else None
    (worker, count, sizes, fields, targets, profile_label, cases, explicit,
     inferred, steps) = core.compile_frame(ast, effects, event_catalog, name, code, body, dict(
        owner=owner, declarations=declarations, initial=initial, actions=actions,
        inline=inline, parked=parked, direct_timer=direct_timer, timer_init=timer_init,
        scope=context, registry=frame_controls, controls=set(control_locals),
        readers=None if readers is None else set(readers), shapes=shape_inputs or {},
        bind=control_slots is not None, staging=staging is not None, film=bool(film),
        marker=bool(marker_bound), screen=bool(screen_bound), series=bool(series),
        parent=shared_parent or "", timed=timed_models(),
    ))
    verify_worker(worker)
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
        worker = bind_overlay(worker, owner, fields, overlay, overlays)
    if control_slots is not None:
        control_slots.extend(explicit)
    if inferred_slots is not None:
        inferred_slots[owner] = inferred
        if hasattr(inferred_slots, "record_steps"):
            inferred_slots.record_steps(owner, steps)
    return worker, count, dict(sizes)
