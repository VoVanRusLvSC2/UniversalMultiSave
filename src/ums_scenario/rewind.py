"""Plan the handover between old mission threads and restored handlers."""

import json
from . import editor_transaction as editor

from .native import core


def rewind_facts(code, point_ids=()):
    from .frontend.recovery_ast import _analysis
    return json.loads(_analysis().rewind_facts(code, list(point_ids)))


def rewind_handlers(code, adapter, lifecycle, plan=None, required=(), session_modes=None):
    """Publish a validated handover to the current map's lifecycle."""
    from .frontend.recovery_ast import _analysis
    facts = rewind_facts(code) if plan is None else plan
    request = json.dumps((facts, list(required)), separators=(",", ":"))
    patched, report, before, restore, install = _analysis().rewind_handlers(
        adapter, request, session_modes or {})
    lifecycle.before_load.extend(before)
    lifecycle.restore.extend(restore)
    lifecycle.install.extend(install)
    return patched, report


def rewrite_conditions(root, code):
    script, count, patches = core.placed_conditions(editor.snapshot(root), code)
    editor.apply(root, patches)
    return script, count


def persistent_arrays(source, *, scalar=False, strict=False, finite=None, spans=None, models=None):
    from .frontend.recovery_ast import _analysis
    calls, timed = _analysis().marker_inventory(source, scalar, strict)
    for name, duration, model in timed:
        if finite is not None:
            finite.add(name)
        if spans is not None:
            spans[name] = duration
        if models is not None:
            models[name] = model
    return dict(calls)


def marker_preflight(markers, lifecycle, clocks=None):
    """Check the selected A/B record before either world or live handles are touched."""
    checks = core.marker_preflight(list(markers), clocks or {})
    if checks and lifecycle is not None:
        lifecycle.bind(24, "UMSR_CheckMarkers")
    return checks


def objective_pings(source, lifecycle, clocks=None):
    """Join direct and campaign markers in their original storage order."""
    from .frontend.recovery_ast import _analysis
    code, keys = _analysis().objective_pings(source, clocks or {})
    if keys and lifecycle is not None:
        lifecycle.capture.append("UMSR_SavePings();")
        lifecycle.restore.append("UMSR_LoadPings();")
    return code, keys


def worker_ping_drops(source, markers):
    """Retire the original cell without re-evaluating the cursor."""
    from .frontend.recovery_ast import _analysis
    return _analysis().marker_drops(source, list(markers)) if markers else source
