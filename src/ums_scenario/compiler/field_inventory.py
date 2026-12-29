"""Inventory map fields before binding and emitting their transfers.

Classifiers return True when a declaration has a final disposition, including
an explicit exclusion. Only portable rows are appended to the transfer list.
"""
from __future__ import annotations

import re
from collections.abc import Collection, Mapping
from dataclasses import dataclass, field
from typing import TYPE_CHECKING

from ..analysis.field_names import library_credential
from .ui_candidates import window
from ..source import PARTIAL, TYPES, UI, shape

if TYPE_CHECKING:
    from ..analysis.globals import ScriptState
    from .displaced import Handoffs
    from .window_templates import WindowPlan


@dataclass(frozen=True, slots=True)
class Declarations:
    source: str
    code: str
    expanded: bool
    scripts: ScriptState
    script_paths: Collection
    named: Collection
    pins: Mapping
    unused: Collection
    other: Mapping | None
    owners: Mapping
    hints: Mapping
    stock: Collection
    managed_fields: Mapping
    unit_fields: Collection
    manual: dict


@dataclass(frozen=True, slots=True)
class Lifetime:
    destroyed: Collection
    destroyed_all: Collection
    empty_handles: Mapping
    reset_members: Mapping
    goals: Collection
    member_goals: Mapping
    visual_paths: Collection
    startup_timers: Collection
    timer_ui: WindowPlan
    boards: Collection
    retiring_boards: Collection
    checked_boards: Collection
    cinema: bool


@dataclass(frozen=True, slots=True)
class Subscriptions:
    persistent: Mapping
    factories: Mapping
    timer_filters: Mapping
    batch_handlers: Mapping
    clock_keys: Mapping
    range_points: Mapping
    region_events: Mapping
    player_events: Mapping


@dataclass(frozen=True, slots=True)
class Widgets:
    ui_retirement: Mapping
    art_windows: Collection
    builders: Mapping
    private: Collection
    shell_claims: Collection
    image_recipes: Mapping


@dataclass(frozen=True, slots=True)
class Regions:
    startup_fields: Mapping
    batch_fields: Collection
    handoffs: Handoffs | None


@dataclass(frozen=True, slots=True)
class Inventory:
    report: list
    rows: list
    absent: set
    derived: dict
    fixed_triggers: dict
    immediate: dict
    pending_units: dict
    tick_triggers: set
    managed_triggers: dict
    isolated: dict
    live_fields: dict
    dormant: dict
    empty_controls: set
    observed: set
    grids: set
    bindings: dict
    geometries: dict
    region_args: dict
    region_sources: dict
    placed_fields: set
    dynamic_regions: set
    dispatch_candidates: dict[int, int] = field(default_factory=dict)


def skip_declaration(path, t, loops, decl: Declarations, out: Inventory) -> bool:
    if path.lower().startswith("gt_ums"):
        return True
    # Unowned revealers still need the live null guard for opaque writes.
    if path in decl.unused and (t!="revealer" or shape(path) in decl.owners):
        out.report.append(f"Unused\t{t}\t{path}\tAST declaration only, no parent copies or escapes")
        return True
    if t=="bank" and path.split("[",1)[0] in decl.scripts.unused_banks:
        out.report.append(f"Unused\t{t}\t{path}\tAST declaration only, no initializer, reads or writes")
        return True
    if library_credential(path, t):
        if path in decl.scripts.private_phases and path in decl.owners:
            out.report.append(f"Partial\t{t}\t{path}\t{decl.owners[path]}")
            return True
        out.report.append(f"Unsupported\t{t}\t{path}\tLibrary credential retained by the live library, excluded from portable banks")
        return True
    # Independent exports take precedence over a display-name match.
    anonymous = any(
        kind == "gt" or name not in decl.named
        for kind, name in re.findall(r"\b(gv|lv|gt)_([a-z]{16})\b", path)
    )
    if path in decl.script_paths:
        out.report.append(f"ScriptGlobal\t{t}\t{path}\tMap-owned Galaxy declaration")
    elif path in decl.pins:
        identity = "PinnedTrigger" if t == "trigger" else "PinnedMember"
        binding="Map revision" if str(decl.pins[path]).startswith("script:") else "GUI ID"
        out.report.append(f"{identity}\t{t}\t{path}\t{binding} {decl.pins[path]}")
    elif (decl.other is not None and decl.other.get(path) != (t, loops)) or (
        decl.other is None and anonymous
    ):
        out.report.append(
            f"Unstable\t{t}\t{path}\tDeclaration changed or name is unstable"
        )
        return True
    return False


def skip_handle(path, t, loops, managed, decl: Declarations, life: Lifetime, out: Inventory) -> bool:
    root = path.split("[", 1)[0]
    if (t in ("sound","region") and path not in decl.scripts.static_refs
            and path not in decl.scripts.literal_handles and path not in decl.scripts.private_phases
            and (life.reset_members.get(shape(path))==t or
                 ("." not in path and life.empty_handles.get(root)==t and root not in decl.scripts.include_names
                  and ("SoundStop" if t=="sound" else "RegionSetCenter") not in decl.scripts.include_names))):
        out.absent.add(path)
        out.report.append(f"Supported	{t}	{path}	AST invariant null. Explicit bank marker, preflight and restore readback.")
        out.rows.append((path,t,loops))
        return True
    if t=="TimerWindow" and shape(path) in life.timer_ui.idle:
        owner, size = life.timer_ui.idle[shape(path)]
        if (not loops and size=="-") or (len(loops)==1 and str(loops[0][1])==size):
            out.absent.add(path)
            out.report.append(f"Supported\tTimerWindow\t{path}\tAST invariant zero. Disconnected action, explicit marker and readback.")
            out.report.append(f"IdleWindow50\tTimerWindow\t{path}\t{owner}\t{size}")
            out.rows.append((path,t,loops))
            return True
    evidence = decl.managed_fields.get(shape(path))
    if evidence and evidence[0] == t:
        out.report.append(f"{evidence[1]}\t{t}\t{path}\t{evidence[2]}")
        return True
    if decl.expanded and shape(path) in decl.owners and t in ("Ping", "actor", "revealer"):
        from ..analysis.vision_grids import owner_status
        status, reason = owner_status(t, path, decl.owners[shape(path)], decl.scripts)
        out.report.append(f"{status}\t{t}\t{path}\t{reason}")
        return True
    if (
        not managed
        and t in {"Ping", "TimerWindow", "Objective"}
        and (shape(path) in life.destroyed or t in life.destroyed_all)
        and not (
            t == "TimerWindow"
            and life.timer_ui.recipes.get(shape(path))
            and t not in life.destroyed_all
        )
    ):
        out.report.append(
            f"Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys this handle"
        )
        return True
    if decl.expanded and not loops and t in ("actorscope","wave") and decl.scripts.unit_handles.get(path) in decl.unit_fields:
        out.derived[path]=decl.scripts.unit_handles[path]
        out.report.append(f"Partial\t{t}\t{path}\tAST unit reference via {out.derived[path]}, engine internals not captured")
        out.rows.append((path,t,loops))
        return True
    if decl.expanded and path in decl.scripts.literal_handles and not loops:
        out.report.append(f"Partial\t{t}\t{path}\tAST literal factory, null or one immutable value. No engine internals")
        out.rows.append((path,t,loops))
        return True
    if decl.expanded and path in decl.scripts.static_refs and t in ("trigger","region") and not loops:
        if t=="region" and path in decl.scripts.area_aliases:
            from .region_aliases import verdict
            verdict(path,decl.scripts.static_refs[path],out.report)
        else:
            out.report.append(f"Partial\t{t}\t{path}\tAST reference from {len(decl.scripts.static_refs[path])} validated targets, null preserved")
        out.rows.append((path,t,loops))
        return True
    return False


def trigger(path, t, loops, decl: Declarations, events_plan: Subscriptions, out: Inventory) -> bool:
    if decl.expanded and t=="trigger" and not loops and path in decl.scripts.worker_triggers:
        callback,worker = decl.scripts.worker_triggers[path]
        out.fixed_triggers[path] = callback
        if worker is None:
            out.immediate[path] = callback
            out.report.append(f"Supported\ttrigger\t{path}\tPrivate eventless callback {callback}. Materialized before registration, logical counters tracked")
            out.report.append(f"ImmediateTrigger\t{path}\t{callback}")
            out.rows.append((path,t,loops))
            return True
        out.report.append(f"Supported\ttrigger\t{path}\tPrivate eventless worker {worker}. Callback checked on save and restore, flags and counters registered")
        out.report.append(f"WorkerTrigger\t{path}\t{callback}\t{worker}")
        out.rows.append((path,t,loops))
        return True
    if t=="trigger" and not loops and path in events_plan.persistent:
        if len(events_plan.persistent[path]) == 3:
            out.pending_units[path] = (len(out.report), *events_plan.persistent[path])
            out.report.append(f"Partial\ttrigger\t{path}\tLive callback and counters only")
            out.rows.append((path,t,loops))
            return True
        callback, events = events_plan.persistent[path][:2]
        if len(events_plan.persistent[path])==4:
            for kind, target, uid, tail, center in events_plan.persistent[path][3]:
                decl.scripts.required_listeners.append((kind,target,uid,tail,center))
                out.report.append(f"PlacedSubscription\t{target}\t{uid}\t{kind}\t{int(center)}")
        out.fixed_triggers[path] = callback
        from .subscriptions import describe_binding, binding_report
        binding_report(path, callback, events_plan.range_points, events_plan.region_events, events_plan.player_events, out.report)
        if path in events_plan.timer_filters:
            out.report.append("\t".join(("TimerFilter49","trigger",path,callback,*events_plan.timer_filters[path])))
        if path in events_plan.batch_handlers:
            out.report.append(f"Partial\ttrigger\t{path}\tShared region replay. Engine delivery order pending verification")
        else:
            detail = describe_binding(path, callback, events, decl.scripts, events_plan.clock_keys, out.tick_triggers)
            if path in decl.scripts.named_inputs:
                number, owner, size, digest = decl.scripts.named_inputs[path]
                if callback!=owner:
                    raise ValueError(f"Conflicting named region callback {path}")
                detail += " Ordered region identities checked before restore."
                ids = ",".join(map(str,decl.scripts.region_ids))
                out.report.append(f"NamedInput50\ttrigger\t{path}\t{callback}\t{number}\t{size}\t{digest}\t{ids}")
            if path in decl.scripts.unit_inputs:
                number, owner, args = decl.scripts.unit_inputs[path]
                if callback!=owner:
                    raise ValueError(f"Conflicting startup unit callback {path}")
                detail += " Null startup unit selector checked before restore."
                out.report.append(f"UnitInput50\ttrigger\t{path}\t{callback}\t{number}\t{args}")
            if path in decl.scripts.key_inputs:
                number, owner, args = decl.scripts.key_inputs[path]
                if callback!=owner:
                    raise ValueError(f"Conflicting startup key callback {path}")
                detail += " Observed key checked before restore."
                out.report.append(f"KeyInput50\ttrigger\t{path}\t{callback}\t{number}\t{args}")
            if path in events_plan.timer_filters:
                detail += " Timer filter with verified startup operands."
            out.report.append(detail)
        out.rows.append((path,t,loops))
        return True
    if t=="trigger" and not loops and path in events_plan.factories:
        out.managed_triggers[path]=events_plan.factories[path]
        out.rows.append((path,t,loops))
        event=events_plan.clock_keys.get(path,"no events")
        out.report.append(f"TriggerFactory\ttrigger\t{path}\tAST callback {events_plan.factories[path]}, {event}, live and retired records")
        return True
    if path in decl.script_paths and t == "trigger" and re.search(
        r"\bTriggerDestroy\s*\(\s*" + re.escape(re.match(r"\w+",path)[0]) + r"\b",decl.code
    ):
        out.report.append(f"Unsupported\t{t}\t{path}\tDestroyed script trigger")
        return True
    return False


def widget(path, t, loops, decl: Declarations, widgets: Widgets, out: Inventory) -> bool:
    if path in decl.script_paths and t=="Control" and path in widgets.image_recipes:
        out.report.append(f"ImageRebind\tControl\t{path}\tRecreate literal image on surviving dialog")
        out.rows.append((path,t,loops))
        return True
    if decl.expanded and decl.scripts.external_widgets.get(shape(path)) == t:
        out.report.append(f"Partial\t{t}\t{path}\tExternal UI until global reset. No recreation after lifetime ends")
        out.rows.append((path,t,loops))
        return True
    parent = decl.scripts.guarded_widgets.get(shape(path))
    if decl.expanded and parent and ((t=="Dialog" and parent==path) or (t=="Control" and parent!=path)):
        out.isolated[path]=parent
        out.report.append(f"Partial\t{t}\t{path}\tLive UI only. Skip retired parent {parent}")
        out.rows.append((path,t,loops))
        return True
    if (decl.expanded and t in UI and decl.scripts.widgets.get(shape(path)) == t
            and shape(path) not in decl.scripts.scalar_widgets and shape(path) not in widgets.shell_claims
            and path not in decl.stock and path not in widgets.image_recipes
            and not (t == "Control" and loops and re.match(r"lib\w+_gv_", path))):
        # A separately tracked child may share an indexed window.
        # resolve() validates the projection and bounds before using it.
        # An unrelated Destroy activates the isolation scan. Keep the
        # same typed ownership proof for local children in either case.
        if t=="Dialog" and path in widgets.art_windows and path in widgets.builders and path in widgets.private:
            out.report.append(window(path))
        else:
            root = path.split(".", 1)[0].split("[", 1)[0]
            if t == "Dialog" or root not in decl.scripts.include_names:
                out.live_fields[path] = t
            out.report.append(window(path, isolated=True) if t == "Dialog" else
                              f"Partial\t{t}\t{path}\tAST isolated UI lifetime, live properties only")
        out.rows.append((path,t,loops))
        return True
    if (decl.expanded and t=="Control" and not loops and path not in decl.stock
            and path in decl.scripts.sentinel_reads):
        out.empty_controls.add(path)
        out.report.append(f"Supported\tControl\t{path}\tEmpty handle. No reachable constructor. Value checked after load.")
        out.report.append(f"EmptyControl50\tControl\t{path}\t{','.join(decl.scripts.sentinel_reads[path])}")
        out.rows.append((path,"int",loops))
        return True
    if decl.expanded and path in decl.script_paths and t in UI and path in decl.scripts.dormant_widgets:
        kind,wrapper=decl.scripts.dormant_widgets[path]
        if t==kind:
            out.report.append(f"DefaultOnly\t{t}\t{path}\tAST uncalled library action {wrapper}, verify sentinel")
            out.dormant[path]=kind
            out.rows.append((path,"int",loops))
            return True
    if decl.expanded and t in UI and path not in decl.stock and decl.scripts.vacant_widgets.get(shape(path))==t:
        out.report.append(f"Supported\t{t}\t{path}\tAST default only. No constructor, escape or other write.")
        out.rows.append((path,"int",loops))
        return True
    if decl.expanded and path in decl.script_paths and t in UI and path not in decl.stock and decl.scripts.observed_widgets.get(shape(path))==t:
        out.observed.add(path)
        out.report.append(f"Partial\t{t}\t{path}\tAST registered instances. See WidgetFactory for available recreation.")
        out.rows.append((path,t,loops))
        return True
    if path in decl.script_paths and t in UI and path not in decl.stock and widgets.ui_retirement["script"]:
        out.report.append(f"Unsupported\t{t}\t{path}\tUntracked script UI lifetime")
        return True
    if t in UI and path not in decl.stock and widgets.ui_retirement["global_ui"]:
        out.report.append(
            f"Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys UI handles"
        )
        return True
    if decl.expanded and path in decl.script_paths and re.match(r"lib\w+_gv_",path) and t=="Control" and loops:
        # Keep large menu grids out of the mod's fixed-size widget registry.
        out.grids.add(path)
        out.report.append(f"Partial\tControl\t{path}\tPlacement, size, flags, live inputs, fades and recorded properties on live library controls")
        out.rows.append((path,t,loops))
        return True
    return False


def region_or_identity(path, t, loops, decl: Declarations, regions: Regions, out: Inventory) -> bool:
    if decl.expanded and t=="region" and path in decl.scripts.union_events:
        out.bindings[t]=decl.scripts.region_ids
        out.report.append(f"Supported\tregion\t{path}\tOwned union. Literal base, extension, bounds and subscription identity checked.")
        out.rows.append((path,t,loops))
        return True
    if decl.expanded and t=="region" and shape(path) in decl.scripts.private_shapes:
        form=decl.scripts.private_shapes[shape(path)]
        out.geometries[path]=form
        out.report.append(f"Supported\tregion\t{path}\tPrivate {form} bounds, null and readback. AST excludes escaping handles.")
        out.rows.append((path,t,loops))
        return True
    if decl.expanded and t=="region":
        out.bindings[t]=decl.scripts.region_ids
        recipe = decl.scripts.mixed_regions.get(path)
        if not loops and path not in regions.startup_fields and path not in regions.batch_fields and not recipe:
            from .rectangle_sites import bind as bind_rectangle
            recipe = bind_rectangle(path,decl.source,regions.handoffs,decl.scripts,out.report)
        if not loops and recipe and path not in regions.startup_fields and path not in regions.batch_fields:
            ids, surfaces=recipe
            out.geometries[path]="MixedRect49:"+",".join(map(str,ids))
            status="Partial" if surfaces else "Supported"
            detail=" External effects need separate verification." if surfaces else ""
            out.report.append(f"{status}\tregion\t{path}\tPlaced ID or constructed rectangle, bounds and null checked.{detail}")
            out.report.append("\t".join(("MixedRect49","region",path,out.geometries[path].partition(":")[2],*surfaces)))
            out.rows.append((path,t,loops))
            return True
        if (not loops and path in regions.batch_fields) or (path.endswith("[i0]") and
                any(name.startswith(path[:-4]+"[") for name in regions.batch_fields)):
            out.report.append(f"Supported\tregion\t{path}\tOrdered shared registration, immutable geometry, bounds readback and stable frame identity. Handler delivery assessed separately")
            out.rows.append((path,t,loops))
            return True
        if not loops and path in regions.startup_fields:
            out.placed_fields.add(path)
            status="Partial" if path in decl.scripts.mutable_geometry else "Supported"
            note=" Additive geometry may change." if path in decl.scripts.mutable_geometry else ""
            out.report.append(f"{status}\tregion\t{path}\tStartup identity, host and offset.{note}")
            out.rows.append((path,t,loops))
            return True
        if not loops and path in out.region_sources:
            fn, codes = out.region_sources[path]
            out.region_args[path] = codes
            out.report.append(f"Supported\tregion\t{path}\tStartup argument via {fn}. Verified source set and null.")
            out.report.append("\t".join(("RegionArgument49","region",path,fn,*map(str,codes))))
            out.rows.append((path,t,loops))
            return True
        if shape(path) in decl.scripts.placed_origins:
            out.placed_fields.add(path)
            out.report.append(f"Supported\tregion\t{path}\tManifest-only reference, null, host and offset. Subscription lifetime checked separately.")
            out.rows.append((path,t,loops))
            return True
        out.dynamic_regions.add(path)
        placed="Placed ID, " if decl.scripts.region_ids else ""
        out.report.append(f"Partial\tregion\t{path}\t{placed}null and same-session dynamic identity with offset. Foreign dynamic regions remain unverified")
        out.rows.append((path,t,loops))
        return True
    if decl.expanded and t in decl.scripts.identities:
        out.bindings[t]=decl.scripts.identities[t]
        out.report.append(f"Partial\t{t}\t{path}\tVerified reference by map identity only. External state stays live.")
        out.rows.append((path,t,loops))
        return True
    return False


def value(path, t, loops, managed, decl: Declarations, life: Lifetime, widgets: Widgets, out: Inventory) -> None:
    if managed:
        if shape(path) in life.member_goals:
            slots, objective_factories, chain = life.member_goals[shape(path)]
            out.report.append(f"ObjectiveMember50\tObjective\t{path}\t{','.join(map(str,slots))}\t{','.join(objective_factories)}\t{','.join(chain)}")
        mode, reason = (
            "Supported",
            "Managed objective with text, state, visibility and lifetime",
        )
    elif decl.expanded and t=="Objective":
        mode,reason="Partial","Live objective text, state, priority, primary, audience and visibility. Lifetime not proven"
    elif decl.expanded and t=="actor" and shape(path) in life.visual_paths:
        mode,reason="Partial","AST factory and observed transform messages. Animation phase and actor lifetime estimated."
        if shape(path) in decl.scripts.conditional_actors:
            reason += " Conditional factory. Unregistered last actor reported at capture."
    elif decl.expanded and t == "sound":
        mode, reason = "Partial", "Tracked playback and host or position. Offset estimated. Expired and untracked handles become null."
    elif t == "revealer":
        # Never infer absence from the declaration alone. Check the live handle
        # during both capture passes and reject surprises from external code.
        leaf = path.rsplit(".", 1)[-1].split("[")[0]
        if decl.expanded and len(re.findall(r"\b" + re.escape(leaf) + r"\b", decl.code)) == 1:
            out.absent.add(path)
            mode, reason = (
                "Partial",
                "Absent only. A non-null handle blocks capture.",
            )
        else:
            mode, reason = "Unsupported", PARTIAL[t]
    elif t in PARTIAL:
        if decl.expanded and t == "trigger":
            # Remember the precise row and diagnostic while the generic
            # transfer is provisional. Pending unit bindings resolve later.
            out.dispatch_candidates[len(out.rows)] = len(out.report)
        mode, reason = "Partial", PARTIAL[t]
        if decl.expanded and t in UI:
            out.live_fields[path] = t
    elif t in TYPES or t in {"playergroup","bitmask"}:
        mode, reason = "Supported", "Typed checkpoint value"
    elif t == "Cutscene" and life.cinema:
        mode, reason = (
            "Partial",
            "Tracked scene slot, estimated cursor or named bookmark",
        )
    else:
        mode, reason = "Unsupported", "No safe value decoder or live handle binding"
    if t == "int" and shape(path) in life.boards:
        mode, reason = "Partial", "Board slots and observed text, header, icon, font, color, anchor and visibility"
    if path in life.retiring_boards:
        out.report.append(f"BoardRelease50\tint\t{path}\t{shape(path)}")
    if t=="int" and path in life.checked_boards:
        mode, reason = "Supported", "Private board slot. Checked identity, observed cells, sort and per-player flags"
    if decl.expanded and t == "timer":
        reason = (
            "Observed start, clock and period. Unobserved timers retain pause only."
        )
    if decl.expanded and t=="fixed" and path in decl.scripts.clock_ages:
        reason = "Relative timestamp restored against the provider's native clock"
        out.report.append(f"ClockAge50\tfixed\t{path}\t{decl.scripts.clock_ages[path]}\t{loops[0][1]}")
    if decl.expanded and t=="timer" and path in life.startup_timers:
        mode, reason = "Supported", ("Startup timer array" if loops else "Single startup timer") + ". Observed interval, clock, remaining time and logical pause checked"
    if decl.expanded and t=="timer" and path in life.timer_ui.retired:
        mode, reason = "Supported", "Private countdown timer. Recreate or retire, verify presence, duration, remaining time and logical pause"
    if t == "TimerWindow":
        mode, reason = life.timer_ui.describe(path, mode, reason, out.report)
    if mode == "Partial" and t == "Dialog" and path in widgets.builders:
        out.report.append(window(path))
    else:
        out.report.append(f"{mode}\t{t}\t{path}\t{reason}")
    out.rows.append((path, t, loops))
