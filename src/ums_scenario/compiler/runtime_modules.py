"""Assemble only the runtime modules required by the final field layout."""
from ..native import core
from ..templates import galaxy
from . import dispatch


def emit_helpers(lines, rows, report, *, timer_ui, **facts):
    code, audit = core.runtime_helpers(rows, private_windows=timer_ui.checked, **facts)
    lines.extend(code)
    report.extend(audit)


def emit_event_tables(lines, rows, report, checks, signature, scripts, tables, derived):
    """Preserve listener order across field and wait dispatchers."""
    from . import circles
    circles.register(scripts.circle_events, rows, report, checks, lines)
    if scripts.local_events:
        from . import local_listeners
        signature=(signature,"local-listeners50",sorted(scripts.local_events.items()))
        checks.extend(core.check_listeners(scripts.local_events, False))
        for guard,plan in sorted(scripts.local_events.items()):
            lines.append(local_listeners.render(guard,plan))
            report.append("\t".join(("LocalListener50", guard, *plan)))
    if scripts.union_events:
        from . import union_listeners
        signature=(signature,"union-listeners50",sorted(scripts.union_events.items()))
        checks.extend(core.check_listeners(scripts.union_events, True))
        for area,plan in sorted(scripts.union_events.items()):
            lines.append(union_listeners.render(area,plan))
            report.append("\t".join(("UnionListener50", area, *plan)))
    if scripts.region_batches:
        from .regions import region_codes
        from .region_batches import render
        codes={k:n for k,_,n in region_codes(scripts.region_ids,scripts.startup_regions)}
        for number,batch in enumerate(scripts.region_batches,1):
            batch_observed = number in scripts.observed_batches
            lines.append(render(number,batch,codes,observed=batch_observed))
            if batch_observed:
                report.append(f"RegionOrder50\t{number}\t{batch[0]}")
            for name,callback in batch[2].items():
                report.append(f"RegionHandler49\t{number}\t{name}\t{callback}")
            checks.append(f'    if (!UMSB49_IO{number}(1)) {{ DataTableSetString(true,"UMS.Block","Invalid shared region batch {number}"); return false; }}')
            report.append(f"RegionReplay49\t{number}\t{batch[0]}\t{len(batch[2])}")
    lines.extend(dispatch.emit(table) for table in tables)
    if any(t=="wave" and path in derived for path,t,_ in rows):
        lines.append(galaxy("WaveMembership"))
    checks.extend(dispatch.call(table,1) for table in tables)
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
