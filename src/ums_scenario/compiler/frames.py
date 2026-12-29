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
    from ..frontend.recovery_ast import _analysis, verify_worker
    import json

    # Older callers supplied the collection of rejected sites itself.
    if not isinstance(skipped, int):
        skipped = len(skipped)
    kinds = {kind for _, _, _, widths in workers.values() for kind in widths}
    region_code = doodad_code = ""
    if "region" in kinds:
        from .regions import region_runtime
        region_code = region_runtime(regions, startup_regions)
    if "doodad" in kinds and doodads:
        from ..analysis.identities import definition
        doodad_code = definition("doodad", doodads)
    overlay_rows = [(owner, slot) for owner, (_, slot) in (overlays or {}).items()]
    recipes = {owner: json.dumps(recipe) for owner, (recipe, _) in (overlays or {}).items()}
    runtime, entries, notes = core.frame_runtime(_analysis(), _rows(workers), {
        "controls": live_controls or {},
        "install": list(install), "refresh": list(refresh),
        "skipped": skipped, "unsafe_handles": set(unsafe), "observed": bool(observed),
        "independent": bool(independent_clock), "doodads": list(doodads),
        "regions": region_code, "doodad_module": doodad_code,
        "staging": staging or {}, "scroll": bool(scroll_checks),
        "screen": screen or "", "overlays": recipes, "overlay_slots": overlay_rows,
    })
    verify_worker(runtime)
    if window_report is not None:
        window_report.extend(notes)
        for owner, cell, field, steps in scroll_checks:
            pcs = ",".join(map(str, steps))
            window_report.append(f"ScrollSlot50\t{owner}\t{cell}\t{field}\t{pcs}")
    return "\n".join([runtime, *entries])
