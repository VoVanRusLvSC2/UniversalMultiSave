"""Assemble only the runtime modules required by the final field layout."""
from ..native import core


def emit_helpers(lines, rows, report, *, timer_ui, **facts):
    code, audit = core.runtime_helpers(rows, private_windows=timer_ui.checked, **facts)
    lines.extend(code)
    report.extend(audit)


def emit_event_tables(lines, rows, report, checks, signature, scripts, tables, derived):
    """Preserve listener order across field and wait dispatchers."""
    if scripts.local_events:
        signature = (signature, "local-listeners50", sorted(scripts.local_events.items()))
    if scripts.union_events:
        signature = (signature, "union-listeners50", sorted(scripts.union_events.items()))
    bodies, guards, audit = core.event_tables(rows, scripts, tables, derived)
    lines.extend(bodies)
    checks.extend(guards)
    report.extend(audit)
    return signature


def emit_world(lines, rows, report, *, expanded, scripts, visuals, table_visuals, bindings,
               geometries, area_slots, isolated, observed, reset_labels, source, cinema):
    definitions, shapes = [], []
    if bindings:
        from ..analysis.identities import definition
        from .regions import field_regions
        for kind, keys in bindings.items():
            definitions.append(field_regions(keys, scripts.startup_regions)
                               if kind == "region" else definition(kind, keys))
    if geometries:
        from .regions import field_shapes
        field_shapes(shapes, geometries, area_slots, scripts)
    code, audit, isolated_io, ai = core.runtime_world(
        source, definitions, shapes, visuals=visuals, table_visuals=table_visuals,
        camera=expanded and scripts.camera_sites, mask=any(t == "bitmask" for _, t, _ in rows),
        isolated=isolated, external=scripts.external_widgets, observed=observed,
        reset_labels=reset_labels, cinema=cinema,
    )
    lines.extend(code)
    report.extend(audit)
    return isolated_io, ai
