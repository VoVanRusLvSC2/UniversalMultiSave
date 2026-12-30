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


def emit_frames(workers, skipped, unsafe=(), install=(), refresh=(), observed=False,
                regions=(), independent_clock=False, doodads=(), startup_regions=(),
                staging=None, live_controls=None, overlays=None, window_report=None,
                scroll_checks=(), screen=None, *, dispatch=None):
    """Marshal worker receipts. Rust validates and publishes the assembled module."""
    from ..frontend.recovery_ast import _analysis
    import json

    overlay_rows = [(owner, slot) for owner, (_, slot) in (overlays or {}).items()]
    recipes = {owner: json.dumps(recipe) for owner, (recipe, _) in (overlays or {}).items()}
    runtime, notes, callback, sites, owners = core.frame_runtime(_analysis(), _rows(workers), {
        "controls": live_controls or {},
        "install": list(install), "refresh": list(refresh),
        "skipped": skipped if isinstance(skipped, int) else len(skipped),
        "unsafe_handles": set(unsafe), "observed": bool(observed),
        "independent": bool(independent_clock), "doodads": list(doodads),
        "regions": regions, "startup_regions": startup_regions,
        "staging": staging or {}, "checks": list(scroll_checks),
        "screen": screen or "", "overlays": recipes, "overlay_slots": overlay_rows,
        "receipts": [], "bodies": [], "startup": None, "finalize": dispatch is not None, **(dispatch or {}),
    })
    if window_report is not None:
        window_report.extend(notes)
    return runtime, callback, sites, owners


def frame_io(*args, **kwargs):
    """Emit the standalone runtime for callers without an editor dispatcher."""
    return emit_frames(*args, **kwargs)[0]
