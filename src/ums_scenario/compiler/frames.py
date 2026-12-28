"""Supply map-specific Recovery facts to the native execution frame compiler."""
from ..native import core
from ..templates import galaxy

CAPACITY = core.FRAME_CAPACITY
MAX_OWNERS = core.FRAME_OWNERS
SCROLL_CHECKS = core.SCROLL_CHECKS
CONTROL_INDEX = galaxy("ControlIndex")
bind_scroll_checks = core.frame_scroll


def prior_workers(workers):
    """Expose the legacy spill layout for readers comparing UMS12 banks."""
    return {
        owner: (name, core.prior_units(code) if widths.get("unit") else code, count, widths)
        for owner, (name, code, count, widths) in workers.items()
    }


def _rows(workers):
    return [(owner, name, body, steps, list(widths.items()))
            for owner, (name, body, steps, widths) in workers.items()]


def wait_schemas(workers, joins, doodads=()):
    return core.wait_schemas(_rows(workers), bool(joins), list(doodads))


def wait_schema(workers, joins, doodads=()):
    return wait_schemas(workers, joins, doodads)[0]


def frame_io(workers, skipped, unsafe=(), install=(), refresh=(), observed=False,
             regions=(), independent_clock=False, doodads=(), startup_regions=(),
             staging=None, live_controls=None, overlays=None, window_report=None,
             scroll_checks=(), screen=None):
    """Resolve external references before the native emitter allocates storage."""
    from ..frontend.recovery_ast import panel_stamps, verify_worker
    from .sequence_fades import stage_fades
    from .wait_windows import plan_windows

    # Older callers supplied the collection of rejected sites itself.
    if not isinstance(skipped, int):
        skipped = len(skipped)
    factories = {}
    workers, windows = plan_windows(workers, window_report, factories)
    if window_report is not None:
        for owner, cell, field, steps in scroll_checks:
            pcs = ",".join(map(str, steps))
            window_report.append(f"ScrollSlot50\t{owner}\t{cell}\t{field}\t{pcs}")

    kinds = {kind for _, _, _, widths in workers.values() for kind in widths}
    region_code = doodad_code = stage = overlay = ""
    if "region" in kinds:
        from .regions import region_runtime
        region_code = region_runtime(regions, startup_regions)
    if "doodad" in kinds and doodads:
        from ..analysis.identities import definition
        doodad_code = definition("doodad", doodads)
    stage_checks = []
    if any("int uwHandoffNew;" in worker for _, worker, _, _ in workers.values()):
        from .pending_ui import emit_staging, index_checks
        stage = emit_staging(staging or {}, workers)
        stage_checks.extend(index_checks(staging or {}, workers))

    parents = [owner for owner, (_, worker, _, _) in workers.items() if panel_stamps(worker)[0]]
    io = stage_fades(workers, galaxy("WaitIO"))
    safety = galaxy("WaitSafety")
    if parents:
        from .sequence_vacancy import bind
        io = bind(workers, io)
    if overlays:
        from .overlay import emit_overlays
        overlay = emit_overlays(overlays)
    if screen:
        from .screen_wait import attach
        safety, io = attach(safety, io)

    runtime, entries = core.frame_runtime(_rows(workers), {
        "windows": windows, "factories": set(factories), "controls": live_controls or {},
        "window_factories": "\n".join(factories.values()),
        "io": io, "safety": safety, "install": list(install), "refresh": list(refresh),
        "skipped": skipped, "unsafe_handles": set(unsafe), "observed": bool(observed),
        "independent": bool(independent_clock), "doodads": list(doodads),
        "regions": region_code, "doodad_module": doodad_code, "parents": parents,
        "staging": stage, "stage_checks": stage_checks, "scroll": bool(scroll_checks),
        "screen": screen or "", "overlay": overlay,
        "overlay_slots": [(owner, slot) for owner, (_, slot) in (overlays or {}).items()],
    })
    verify_worker(runtime)
    return "\n".join([runtime, *entries])
