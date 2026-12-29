"""Assemble only the runtime modules required by the final field layout."""
import re

from ..films import CINEMA
from ..native import core
from ..templates import galaxy
from . import dispatch, user_fields

# Only maps already using campaign AI need the campaign natives.
AI_STATE = galaxy("AIOptions")

# Wave membership is stored through UMS unit references. Never save a wave handle.
AI_WAVES = galaxy("AIWaves")


def emit_helpers(lines, rows, report, *, expanded, scripts, absent, checked_boards,
                 timer_ui, factory_positions, positioned, user_rows, motion, families, reconnect):
    if expanded and any(t=="sound" and path not in absent and path not in scripts.static_refs
                        and path not in scripts.literal_handles for path,t,_ in rows):
        from ..templates import sound_records
        lines.append(sound_records())
    if checked_boards:
        lines.extend((galaxy("PrivateBoard"), galaxy("BoardRecord50")))
    if expanded and any(t == "TimerWindow" for _, t, *_ in rows):
        lines.append(galaxy("WindowRecord49"))
    if timer_ui.checked:
        lines.append(galaxy("PrivateWindow"))
    if factory_positions:
        lines.append(galaxy("OwnedReadback48"))
    if positioned:
        lines.append(galaxy("StockPosition"))
    for kind,codec in sorted({(k,c) for _,_,k,c in user_rows}):
        lines.append(user_fields.routine(kind,codec))
    for category,field,kind,codec in user_rows:
        proof="Applied" if codec=="Text" else "Readback"
        report.append(f"UserDataField\t{kind}\t{category}.{field}\t{proof}")
    if motion:
        from .regions import motion_runtime
        lines.append(motion_runtime(motion))
        report.append(f"PlacedMotion\tregion\t{len(motion)}\tOffsets and unit attachments, including direct native targets")

    if families:
        rules=[f'    if (UMST47_Matches(name,"{prefix}",{width})) {{ return c_dataType{kind}; }}'
               for prefix,kind,width in sorted(families,key=lambda item:-len(item[0]))]
        lines.append(galaxy("TableFamilies").replace("@families","\n".join(rules)))
    if reconnect:
        lines.append(galaxy("TriggerReconnect"))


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
               geometries, area_slots, isolated, observed, reset_labels, code, cinema):
    if visuals:
        lines.append(galaxy("ActorState"))
        if table_visuals:
            lines.append(galaxy("ActorTableState"))
    if bindings:
        from ..analysis.identities import definition
        from .regions import field_regions
        lines.extend(field_regions(keys,scripts.startup_regions) if kind=="region" else definition(kind,keys)
                     for kind,keys in bindings.items())
    if expanded and scripts.camera_sites:
        lines.append(galaxy("CameraCheckpoint49"))
    if geometries:
        from .regions import field_shapes
        field_shapes(lines, geometries, area_slots, scripts)
    if any(t=="bitmask" for _,t,_ in rows):
        lines.append(galaxy("MaskValue").replace("@prefix","UMSA47_"))
    isolated_io = bool(isolated or observed or scripts.external_widgets)
    if isolated_io:
        lines.append(galaxy("IsolatedUI"))
    if scripts.external_widgets:
        lines.append(galaxy("ExternalWidget"))
    if observed:
        lines.append(galaxy("ObservedWidget"))
    if reset_labels:
        lines.append(galaxy("InheritedLabel"))
    ai = bool(
        re.search(
            r"\b(?:AICampaignStart|AISetDifficulty|AISetAPM|AIAttackWaveSend|AIWaveSend)\s*\(",
            code,
        )
    )
    if ai:
        lines.append(AI_STATE + AI_WAVES)
        report.append("CampaignAI\t36\tPublic options on active campaign computers")
    if cinema:
        lines.append(CINEMA)
    return isolated_io, ai
