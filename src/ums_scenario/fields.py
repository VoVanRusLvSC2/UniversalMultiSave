"""Generate typed checkpoint readers, writers and UI bindings."""

import hashlib
import re

from .analysis.ownership import ownership
from .analysis.globals import ScriptState
from .analysis.field_names import library_credential, named_variables
from .compiler import live_owners, image_pairs, startup_slots, local_panels, player_images
from .compiler.dialogs import project_families as dialog_families, dialog_templates, dialog_projection
from .compiler.window_templates import window_templates
from .films import CINEMA
from .presentation import binding_key
from .source import (
    PARTIAL,
    PATH,
    TYPES,
    UI,
    clean,
    discover,
    fields,
    read,
    shape,
    symbol,
)
from .templates import Lifecycle, galaxy

# Only maps already using campaign AI need the campaign natives.
AI_STATE = galaxy("AIOptions")

# Wave membership is stored through UMS unit references. Never save a wave handle.
AI_WAVES = galaxy("AIWaves")


def layout_recipes(source, positioned=None):
    """Only direct AST-proven stock bindings with immutable layout paths."""
    from .frontend.recovery_ast import index
    tree = index(source)
    if tree["errors"]:
        return {}
    if positioned is not None:
        startup=tree.get("widgets",{}).get("startupPositions",())
        fixed={name for name,_,_,_,_,sized in startup if not sized}
        moved=set(tree["positionedLayouts"]) | {name for name,_,writes,*_ in startup if writes}
        for name,rows in tree["stockRecipes"]:
            if (name in fixed and name in tree["positionedLayouts"] and len(rows)==1
                    and not rows[0][0] and rows[0][1]=="c_triggerControlTypeButton"):
                positioned.add(name)
            if name in moved and all(r[1]=="c_triggerControlTypePanel" for r in rows):
                positioned.add(name + "".join(f"[i{j}]" for j in range(len(rows[0][0]))))
    return {
        name + "".join(f"[i{j}]" for j in range(len(rows[0][0]))): rows
        for name, rows in tree["stockRecipes"]
    }


def generate(
    source,
    dialogs,
    controls,
    reference=None,
    cinema=False,
    expanded=False,
    named=(),
    lifecycle=None,
    pins=None,
    owners=None,
    scripts=None,
    transformed=None,
    image_recipes=None,
    revision=None,
    clock_keys=None,
    index_controls=False,
    data_folder=None,
    handoffs=None,
):
    """Emit only bindings recognized in this map and list every skipped field."""
    code = clean(source)
    pins = pins or {}
    image_recipes = image_recipes or {}
    owners = owners or {}
    visual_paths = scripts.actor_owners | scripts.conditional_actors if scripts else set()
    if re.search(r"\bUMS_(?:BindScenario|AutoBind)\s*\(", code):
        raise ValueError("Start from the clean map, without prior bindings.")
    from .frontend.recovery_ast import dialog_retirements
    ui_retirement = dialog_retirements(source)
    positioned=set()
    frames = (layout_recipes(source, positioned) if expanded and "DialogControlHookupStandard" in code
              and not ui_retirement["all_controls"] else {})
    if expanded and scripts and not ui_retirement["all_controls"]:
        frames.update(scripts.stock_members)
    stock = set(frames)
    transparent = {path for path, layout in (scripts.transparent_layouts.items() if scripts else ())
                   if path in frames and len(frames[path])==1 and next(iter(frames[path]))[2]==layout}
    external_layouts = {path for path, routes in frames.items()
                        if scripts and path in scripts.stock_members and len(routes)==1
                        and not next(iter(routes))[0] and "[" not in path}
    passive = {path for path in external_layouts
               if tuple(next(iter(frames[path]))[1:])==getattr(scripts,"passive_layouts",{}).get(path)}
    windows = window_templates(source) if expanded else {}
    from .compiler.window_templates import owned_windows
    clock_origins = {}
    record_windows = {}
    owned_clocks = owned_windows(source, windows, scripts.include_names if scripts else (), origins=clock_origins, records=record_windows)
    from .frontend.recovery_ast import private_countdowns
    direct_windows = private_countdowns(source) if expanded else {}
    if scripts:
        direct_windows = {w:args for w,args in direct_windows.items()
                          if w not in scripts.include_names and args[0] not in scripts.include_names}
    private_timers = {args[0] for args in direct_windows.values()}
    retire_timers = ({args[0] for args in private_countdowns(source, retire=True).values()}
                     if private_timers else set())
    retire_timers.intersection_update(private_timers)
    checked_windows = {w:a[0] for w,a in direct_windows.items() if a[0] in retire_timers}
    scripts = scripts or ScriptState()
    scripts.local_panels.clear()
    from .compiler import control_copies
    flag_controls, flag_panels, staged_images, presets, slot_arrays, copies = {}, {}, {}, {}, {}, {}
    split_children = {}
    shell_claims = set()
    if expanded and scripts:
        for host, (panel, base, *_) in scripts.panel_shells.items():
            shell_claims.update((panel,host,shape(base),*scripts.panel_roots[panel][1]))
    seat_candidates=[]
    closed_windows = {}
    art_windows = set()
    selector_windows = {}
    conditional, retained = {}, {}
    builders, children, private = dialog_families(source, flag_controls, flag_panels, staged_images, scripts.include_names, presets, slot_arrays, scripts.local_panels, copies, seat_candidates, split_children, closed_windows, selector_windows, art_windows, conditional, retained) if expanded else ({}, {}, {})
    paired = image_pairs.extend_builders(source, builders) if expanded else {}
    hints = discover(code)
    boards = {
        shape(field) for field in re.findall(
            r"\b(" + PATH + r")\s*=\s*(?:BoardLastCreated|BoardCreate)\s*\(", code
        )
    } if expanded else set()
    track_boards = expanded and bool(boards or re.search(r"\bBoardCreate\s*\(", code))
    from .frontend.recovery_ast import private_boards
    checked_boards = (private_boards(source) & boards) - (scripts.include_names - scripts.private_include_names) if track_boards else set()
    hints.update(scripts.hints)
    hints.update(scripts.external_widgets)
    # A positive id may still name a destroyed object. Never probe such ids.
    destroyed = {
        shape(path)
        for path in re.findall(
            r"\b(?:TimerWindow|Ping|Objective)Destroy\s*\(\s*(" + PATH + r")\s*\)", code
        )
    }
    # Only own objective variables with a direct factory assignment and a clearable lifetime.
    goals = {
        shape(v)
        for v in re.findall(
            r"(?m)^\s*(" + PATH + r")\s*=\s*ObjectiveLastCreated\(\);", code
        )
    }
    if expanded:
        from .frontend.recovery_ast import owned_objectives
        goals.update(owned_objectives(source))
    destroyed_all = set(
        re.findall(r"\b(TimerWindow|Ping|Objective)DestroyAll\s*\(", code)
    )
    other = None
    if reference is not None:
        other = {p: (t, a) for p, t, a in fields(reference, scripts.external_sizes)}
    manual = {symbol(x): "Dialog" for x in dialogs}
    manual.update({symbol(x): "Control" for x in controls})
    report = ["Mode\tType\tField\tReason"]
    if expanded:
        from .analysis.profile_ui import profile_ui_rows
        report.extend(profile_ui_rows(source))
    rows = []
    absent = set()
    empty_handles = {}
    reset_members = {}
    if expanded:
        from .frontend.recovery_ast import index as handle_index
        handle_tree = handle_index(source)
        empty_handles = dict(handle_tree.get("emptyHandles", ()))
        reset_members = dict(scripts.reset_members)
        for key, kind in handle_tree.get("resetOnlyMembers", ()):
            if key.split(".",1)[0].split("[",1)[0] not in scripts.include_names:
                reset_members[key] = kind
    report.extend(scripts.warnings)
    # A hand-written record may also match the GUI naming pattern. Give the
    # parsed declaration exclusive ownership and never serialize a field twice.
    gui_rows = [
        row for row in fields(source, scripts.external_sizes)
        if re.match(r"\w+", row[0])[0] not in scripts.roots
    ]
    roots = {p.split("[", 1)[0] for p, _, _ in gui_rows if "[]." in shape(p)}
    managed_fields = ownership(transformed, roots) if transformed and roots else {}
    grids=set()
    isolated={}
    bindings={}
    geometries={}
    placed_fields=set()
    region_args = {}
    region_sources = {}
    if expanded and scripts.startup_regions:
        from .compiler.regions import region_codes
        targets = {k:n for k,recipe,n in region_codes(scripts.region_ids,scripts.startup_regions)
                   if k not in scripts.mutable_geometry and not str(recipe).startswith("Batch49:")}
        for name,fn,refs in handle_index(source).get("regionArguments", ()):
            if (refs and set(refs) <= targets.keys() and name not in scripts.include_names
                    and fn not in scripts.include_names and len(refs)<=64):
                region_sources[name] = (fn, tuple(targets[r] for r in refs))
    startup_fields={k:v for k,v in scripts.startup_regions if not str(v).startswith("Batch49:")}
    batch_handlers={name:callback for _,_,handlers in scripts.region_batches for name,callback in handlers.items()}
    batch_fields={k for k,v in scripts.startup_regions if str(v).startswith("Batch49:")}
    checks=[]
    dormant={}
    empty_controls=set()
    observed=set()
    from .analysis.records import unused_members
    unused = unused_members(source, gui_rows + scripts.rows) if expanded else set()
    unit_fields = {p for p,t,d in gui_rows + scripts.rows if t=="unit" and not d}
    derived = {}
    script_paths = {name for name,_,_ in scripts.rows}
    from .frontend.recovery_ast import permanent_triggers, trigger_factories
    clock_keys=clock_keys or {}
    factories=trigger_factories(source,clock_keys) if expanded else {}
    timer_fields = {p for p,t,d in gui_rows + scripts.rows if t=="timer" and not d and p not in unused}
    for path,kind,dims in gui_rows + scripts.rows:
        if kind=="timer" and len(dims)==1 and path.endswith("[i0]") and path[:-4].isidentifier() and path not in unused:
            if path[:-4] not in scripts.include_names:
                timer_fields.add(path[:-4]+"["+str(dims[0][1])+"]")
        if kind=="timer" and len(dims)==1 and "." in path and path.count("[i0]")==1 and path not in unused:
            timer_fields.add(path.replace("[i0]", "["+str(dims[0][1])+"]"))
    timer_fields = {path for path in timer_fields if path.split(".",1)[0].split("[",1)[0] not in scripts.include_names}
    startup_timers = set()
    timer_filters = {}
    range_points, player_events, region_events = {}, {}, {}
    persistent = permanent_triggers(source,clock_keys,scripts.region_ids,scripts.point_ids,scripts.region_names,
                                    variable_units=True,timer_fields=timer_fields,placed_listeners=scripts.placed_listeners,
                                    startup_timers=startup_timers, timer_filters=timer_filters, unit_ids=scripts.unit_ids, range_points=range_points, player_events=player_events,
                                    region_events=region_events, unused_actions=scripts.unused_actions) if expanded else {}
    if expanded:
        startup_timers.update(scripts.external_clocks & timer_fields)
        persistent.update(scripts.external_triggers)
        persistent.update({k:(v[1],["TriggerAddEventUnitRegion"]*v[2]) for k,v in scripts.named_inputs.items()})
        persistent.update({k:(v[1],["TriggerAddEventUnitRegion"]) for k,v in scripts.unit_inputs.items()})
        persistent.update({k:(v[1],["TriggerAddEventKeyPressed"]) for k,v in scripts.key_inputs.items()})
        persistent.update({k:(v,[]) for k,v in batch_handlers.items()})
        persistent.update({k:(v[1],[]) for k,v in scripts.circle_events.items()})
        for plan in scripts.library_loops.values():
            if plan.owner:
                for name in set(plan.clocks) & timer_fields:
                    startup_timers.add(name)
                    report.append(f"LibraryClockRead\ttimer\t{name}\tUMSW_Run{plan.owner}")
    startup_timers.difference_update(scripts.include_names)
    for listener, targets in timer_filters.items():
        if not set(targets)<=startup_timers or set(targets).intersection(retire_timers):
            persistent.pop(listener, None)
    from .compiler.window_templates import startup_window_clocks
    window_layouts = {}
    window_clocks = startup_window_clocks(clock_origins, windows, startup_timers, window_layouts)
    for family in record_windows:
        if clock_origins[family] in startup_timers:
            window_clocks[family.replace("[]","[i0]")] = clock_origins[family]
    fixed_triggers = {}
    immediate = {}
    pending_units = {}
    tick_triggers = set()
    managed_triggers={}
    live_fields = {}
    retiring_boards = set()
    if any("[]" in b for b in boards):
        from .frontend.recovery_ast import board_families
        families = board_families(source, scripts.include_names - scripts.private_include_names)
        members = {path for path, kind, _ in gui_rows + scripts.rows
                   if kind == "int" and shape(path) in boards and path not in unused}
        if families == boards == {shape(path) for path in members}:
            retiring_boards = members
            checked_boards.update(members)
    for path, t, loops in gui_rows + scripts.rows:
        if path.lower().startswith("gt_ums"):
            continue
        # Unowned revealers still need the live null guard for opaque writes.
        if path in unused and (t!="revealer" or shape(path) in owners):
            report.append(f"Unused\t{t}\t{path}\tAST declaration only, no parent copies or escapes")
            continue
        if t=="bank" and path.split("[",1)[0] in scripts.unused_banks:
            report.append(f"Unused\t{t}\t{path}\tAST declaration only, no initializer, reads or writes")
            continue
        if library_credential(path, t):
            if path in scripts.private_phases and path in owners:
                report.append(f"Partial\t{t}\t{path}\t{owners[path]}")
                continue
            report.append(f"Unsupported\t{t}\t{path}\tLibrary credential retained by the live library, excluded from portable banks")
            continue
        # Independent exports take precedence over a display-name match.
        anonymous = any(
            kind == "gt" or name not in named
            for kind, name in re.findall(r"\b(gv|lv|gt)_([a-z]{16})\b", path)
        )
        if path in script_paths:
            report.append(f"ScriptGlobal\t{t}\t{path}\tMap-owned Galaxy declaration")
        elif path in pins:
            identity = "PinnedTrigger" if t == "trigger" else "PinnedMember"
            binding="Map revision" if str(pins[path]).startswith("script:") else "GUI ID"
            report.append(f"{identity}\t{t}\t{path}\t{binding} {pins[path]}")
        elif (other is not None and other.get(path) != (t, loops)) or (
            other is None and anonymous
        ):
            report.append(
                f"Unstable\t{t}\t{path}\tDeclaration changed or name is unstable"
            )
            continue
        if t == "int":
            t = "Control" if path in stock else hints.get(shape(path), t)
            for name in list(manual):
                if shape(name) == shape(path):
                    t = manual.pop(name)
        root = path.split("[", 1)[0]
        if (t in ("sound","region") and path not in scripts.static_refs
                and path not in scripts.literal_handles and path not in scripts.private_phases
                and (reset_members.get(shape(path))==t or
                     ("." not in path and empty_handles.get(root)==t and root not in scripts.include_names
                      and ("SoundStop" if t=="sound" else "RegionSetCenter") not in scripts.include_names))):
            absent.add(path)
            report.append(f"Supported	{t}	{path}	AST invariant null. Explicit bank marker, preflight and restore readback.")
            rows.append((path,t,loops))
            continue
        evidence = managed_fields.get(shape(path))
        if evidence and evidence[0] == t:
            report.append(f"{evidence[1]}\t{t}\t{path}\t{evidence[2]}")
            continue
        if expanded and shape(path) in owners and t in ("Ping", "actor", "revealer"):
            reason=owners[shape(path)]
            status="Supported" if t=="Ping" and reason.startswith(("Checked permanent marker ", "Checked marker generations.")) else "Partial"
            report.append(f"{status}\t{t}\t{path}\t{reason}")
            continue
        managed = (
            expanded
            and t == "Objective"
            and shape(path) in goals
            and t not in destroyed_all
        )
        if (
            not managed
            and t in {"Ping", "TimerWindow", "Objective"}
            and (shape(path) in destroyed or t in destroyed_all)
            and not (
                t == "TimerWindow"
                and windows.get(shape(path))
                and t not in destroyed_all
            )
        ):
            report.append(
                f"Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys this handle"
            )
            continue
        if expanded and not loops and t in ("actorscope","wave") and scripts.unit_handles.get(path) in unit_fields:
            derived[path]=scripts.unit_handles[path]
            report.append(f"Partial\t{t}\t{path}\tAST unit reference via {derived[path]}, engine internals not captured")
            rows.append((path,t,loops))
            continue
        if expanded and path in scripts.literal_handles and not loops:
            report.append(f"Partial\t{t}\t{path}\tAST literal factory, null or one immutable value. No engine internals")
            rows.append((path,t,loops))
            continue
        if expanded and path in scripts.static_refs and t in ("trigger","region") and not loops:
            report.append(f"Partial\t{t}\t{path}\tAST reference from {len(scripts.static_refs[path])} validated targets, null preserved")
            rows.append((path,t,loops))
            continue
        if expanded and t=="trigger" and not loops and path in scripts.worker_triggers:
            callback,worker = scripts.worker_triggers[path]
            fixed_triggers[path] = callback
            if worker is None:
                immediate[path] = callback
                report.append(f"Supported\ttrigger\t{path}\tPrivate eventless callback {callback}. Materialized before registration, logical counters tracked")
                report.append(f"ImmediateTrigger\t{path}\t{callback}")
                rows.append((path,t,loops))
                continue
            report.append(f"Supported\ttrigger\t{path}\tPrivate eventless worker {worker}. Callback checked on save and restore, flags and counters registered")
            report.append(f"WorkerTrigger\t{path}\t{callback}\t{worker}")
            rows.append((path,t,loops))
            continue
        if t=="trigger" and not loops and path in persistent:
            if len(persistent[path]) == 3:
                pending_units[path] = (len(report), *persistent[path])
                report.append(f"Partial\ttrigger\t{path}\tLive callback and counters only")
                rows.append((path,t,loops))
                continue
            callback, events = persistent[path][:2]
            if len(persistent[path])==4:
                for kind, target, uid, tail, center in persistent[path][3]:
                    scripts.required_listeners.append((kind,target,uid,tail,center))
                    report.append(f"PlacedSubscription\t{target}\t{uid}\t{kind}\t{int(center)}")
            fixed_triggers[path] = callback
            from .compiler.subscriptions import describe_binding, binding_report
            binding_report(path, callback, range_points, region_events, player_events, report)
            if path in timer_filters:
                report.append("\t".join(("TimerFilter49","trigger",path,callback,*timer_filters[path])))
            if path in batch_handlers:
                report.append(f"Partial\ttrigger\t{path}\tShared region replay. Engine delivery order pending verification")
            else:
                detail = describe_binding(path, callback, events, scripts, clock_keys, tick_triggers)
                if path in scripts.named_inputs:
                    number, owner, size, digest = scripts.named_inputs[path]
                    if callback!=owner:
                        raise ValueError(f"Conflicting named region callback {path}")
                    detail += " Ordered region identities checked before restore."
                    ids = ",".join(map(str,scripts.region_ids))
                    report.append(f"NamedInput50\ttrigger\t{path}\t{callback}\t{number}\t{size}\t{digest}\t{ids}")
                if path in scripts.unit_inputs:
                    number, owner, args = scripts.unit_inputs[path]
                    if callback!=owner:
                        raise ValueError(f"Conflicting startup unit callback {path}")
                    detail += " Null startup unit selector checked before restore."
                    report.append(f"UnitInput50\ttrigger\t{path}\t{callback}\t{number}\t{args}")
                if path in scripts.key_inputs:
                    number, owner, args = scripts.key_inputs[path]
                    if callback!=owner:
                        raise ValueError(f"Conflicting startup key callback {path}")
                    detail += " Observed key checked before restore."
                    report.append(f"KeyInput50\ttrigger\t{path}\t{callback}\t{number}\t{args}")
                if path in timer_filters:
                    detail += " Timer filter with verified startup operands."
                report.append(detail)
            rows.append((path,t,loops))
            continue
        if t=="trigger" and not loops and path in factories:
            managed_triggers[path]=factories[path]
            rows.append((path,t,loops))
            event=clock_keys.get(path,"no events")
            report.append(f"TriggerFactory\ttrigger\t{path}\tAST callback {factories[path]}, {event}, live and retired records")
            continue
        if path in script_paths and t == "trigger" and re.search(
            r"\bTriggerDestroy\s*\(\s*" + re.escape(re.match(r"\w+",path)[0]) + r"\b",code
        ):
            report.append(f"Unsupported\t{t}\t{path}\tDestroyed script trigger")
            continue
        if path in script_paths and t=="Control" and path in image_recipes:
            report.append(f"ImageRebind\tControl\t{path}\tRecreate literal image on surviving dialog")
            rows.append((path,t,loops))
            continue
        if expanded and scripts.external_widgets.get(shape(path)) == t:
            report.append(f"Partial\t{t}\t{path}\tExternal UI until global reset. No recreation after lifetime ends")
            rows.append((path,t,loops))
            continue
        parent = scripts.guarded_widgets.get(shape(path))
        if expanded and parent and ((t=="Dialog" and parent==path) or (t=="Control" and parent!=path)):
            isolated[path]=parent
            report.append(f"Partial\t{t}\t{path}\tLive UI only. Skip retired parent {parent}")
            rows.append((path,t,loops))
            continue
        if (expanded and t in UI and scripts.widgets.get(shape(path)) == t
                and shape(path) not in scripts.scalar_widgets and shape(path) not in shell_claims
                and path not in stock and path not in image_recipes
                and not (t == "Control" and loops and re.match(r"lib\w+_gv_", path))):
            # A separately tracked child may share an indexed window.
            # resolve() validates the projection and bounds before using it.
            # An unrelated Destroy activates the isolation scan. Keep the
            # same typed ownership proof for local children in either case.
            root = path.split(".", 1)[0].split("[", 1)[0]
            if t == "Dialog" or root not in scripts.include_names:
                live_fields[path] = t
            report.append(f"Partial\t{t}\t{path}\tAST isolated UI lifetime, live properties only")
            rows.append((path,t,loops))
            continue
        if (expanded and t=="Control" and not loops and path not in stock
                and path in scripts.sentinel_reads):
            empty_controls.add(path)
            report.append(f"Supported\tControl\t{path}\tEmpty handle. No reachable constructor. Value checked after load.")
            report.append(f"EmptyControl50\tControl\t{path}\t{','.join(scripts.sentinel_reads[path])}")
            rows.append((path,"int",loops))
            continue
        if expanded and path in script_paths and t in UI and path in scripts.dormant_widgets:
            kind,wrapper=scripts.dormant_widgets[path]
            if t==kind:
                report.append(f"DefaultOnly\t{t}\t{path}\tAST uncalled library action {wrapper}, verify sentinel")
                dormant[path]=kind
                rows.append((path,"int",loops))
                continue
        if expanded and t in UI and path not in stock and scripts.vacant_widgets.get(shape(path))==t:
            report.append(f"Supported\t{t}\t{path}\tAST default only. No constructor, escape or other write.")
            rows.append((path,"int",loops))
            continue
        if expanded and path in script_paths and t in UI and path not in stock and scripts.observed_widgets.get(shape(path))==t:
            observed.add(path)
            report.append(f"Partial\t{t}\t{path}\tAST registered instances. See WidgetFactory for available recreation.")
            rows.append((path,t,loops))
            continue
        if path in script_paths and t in UI and path not in stock and ui_retirement["script"]:
            report.append(f"Unsupported\t{t}\t{path}\tUntracked script UI lifetime")
            continue
        if t in UI and path not in stock and ui_retirement["global_ui"]:
            report.append(
                f"Unsupported\t{t}\t{path}\tUnsafeLifetime: the map destroys UI handles"
            )
            continue
        if expanded and path in script_paths and re.match(r"lib\w+_gv_",path) and t=="Control" and loops:
            # Keep large menu grids out of the mod's fixed-size widget registry.
            grids.add(path)
            report.append(f"Partial\tControl\t{path}\tPlacement, size, flags, live inputs, fades and recorded properties on live library controls")
            rows.append((path,t,loops))
            continue
        if expanded and t=="region" and shape(path) in scripts.private_shapes:
            form=scripts.private_shapes[shape(path)]
            geometries[path]=form
            report.append(f"Supported\tregion\t{path}\tPrivate {form} bounds, null and readback. AST excludes escaping handles.")
            rows.append((path,t,loops))
            continue
        if expanded and t=="region":
            bindings[t]=scripts.region_ids
            if not loops and path in scripts.mixed_regions and path not in startup_fields and path not in batch_fields:
                ids, surfaces=scripts.mixed_regions[path]
                geometries[path]="MixedRect49:"+",".join(map(str,ids))
                status="Partial" if surfaces else "Supported"
                detail=" External effects need separate verification." if surfaces else ""
                report.append(f"{status}\tregion\t{path}\tPlaced ID or constructed rectangle, bounds and null checked.{detail}")
                report.append("\t".join(("MixedRect49","region",path,geometries[path].partition(":")[2],*surfaces)))
                rows.append((path,t,loops))
                continue
            if (not loops and path in batch_fields) or (path.endswith("[i0]") and
                    any(name.startswith(path[:-4]+"[") for name in batch_fields)):
                report.append(f"Supported\tregion\t{path}\tOrdered shared registration, immutable geometry, bounds readback and stable frame identity. Handler delivery assessed separately")
                rows.append((path,t,loops))
                continue
            if not loops and path in startup_fields:
                placed_fields.add(path)
                status="Partial" if path in scripts.mutable_geometry else "Supported"
                note=" Additive geometry may change." if path in scripts.mutable_geometry else ""
                report.append(f"{status}\tregion\t{path}\tStartup identity, host and offset.{note}")
                rows.append((path,t,loops))
                continue
            if not loops and path in region_sources:
                fn, codes = region_sources[path]
                region_args[path] = codes
                report.append(f"Supported\tregion\t{path}\tStartup argument via {fn}. Verified source set and null.")
                report.append("\t".join(("RegionArgument49","region",path,fn,*map(str,codes))))
                rows.append((path,t,loops))
                continue
            if shape(path) in scripts.placed_origins:
                placed_fields.add(path)
                report.append(f"Supported\tregion\t{path}\tManifest-only reference, null, host and offset. Subscription lifetime checked separately.")
                rows.append((path,t,loops))
                continue
            placed="Placed ID, " if scripts.region_ids else ""
            report.append(f"Partial\tregion\t{path}\t{placed}null and same-session dynamic identity with offset. Foreign dynamic regions remain unverified")
            rows.append((path,t,loops))
            continue
        if expanded and t in scripts.identities:
            bindings[t]=scripts.identities[t]
            report.append(f"Partial\t{t}\t{path}\tVerified reference by map identity only. External state stays live.")
            rows.append((path,t,loops))
            continue
        if managed:
            mode, reason = (
                "Supported",
                "Managed objective with text, state, visibility and lifetime",
            )
        elif expanded and t=="Objective":
            mode,reason="Partial","Live objective text, state, priority, primary, audience and visibility. Lifetime not proven"
        elif expanded and t=="actor" and shape(path) in visual_paths:
            mode,reason="Partial","AST factory and observed transform messages. Animation phase and actor lifetime estimated."
            if shape(path) in scripts.conditional_actors:
                reason += " Conditional factory. Unregistered last actor reported at capture."
        elif expanded and t == "sound":
            mode, reason = "Partial", "Tracked playback and host or position. Offset estimated. Expired and untracked handles become null."
        elif t == "revealer":
            # Never infer absence from the declaration alone. Check the live handle
            # during both capture passes and reject surprises from external code.
            leaf = path.rsplit(".", 1)[-1].split("[")[0]
            if expanded and len(re.findall(r"\b" + re.escape(leaf) + r"\b", code)) == 1:
                absent.add(path)
                mode, reason = (
                    "Partial",
                    "Absent only. A non-null handle blocks capture.",
                )
            else:
                mode, reason = "Unsupported", PARTIAL[t]
        elif t in PARTIAL:
            mode, reason = "Partial", PARTIAL[t]
            if expanded and t in UI:
                live_fields[path] = t
        elif t in TYPES or t in {"playergroup","bitmask"}:
            mode, reason = "Supported", "Typed checkpoint value"
        elif t == "Cutscene" and cinema:
            mode, reason = (
                "Partial",
                "Tracked scene slot, estimated cursor or named bookmark",
            )
        else:
            mode, reason = "Unsupported", "No safe value decoder or live handle binding"
        if t == "int" and shape(path) in boards:
            mode, reason = "Partial", "Board slots and observed text, header, icon, font, color, anchor and visibility"
        if path in retiring_boards:
            report.append(f"BoardRelease50\tint\t{path}\t{shape(path)}")
        if t=="int" and path in checked_boards:
            mode, reason = "Supported", "Private board slot. Checked identity, observed cells, sort and per-player flags"
        if expanded and t == "timer":
            reason = (
                "Observed start, clock and period. Unobserved timers retain pause only."
            )
        if expanded and t=="timer" and path in startup_timers:
            mode, reason = "Supported", ("Startup timer array" if loops else "Single startup timer") + ". Observed interval, clock, remaining time and logical pause checked"
        if expanded and t=="timer" and path in retire_timers:
            mode, reason = "Supported", "Private countdown timer. Recreate or retire, verify presence, duration, remaining time and logical pause"
        if path in direct_windows:
            reason = "AST guarded window, timer binding, existence and per-player visibility"
        if t=="TimerWindow" and path in checked_windows:
            mode, reason = "Supported", "Private countdown window. Presence and per-player visibility checked against "+checked_windows[path]
        if t == "TimerWindow" and windows.get(shape(path)):
            reason = "Generated builder and per-player visibility"
            if shape(path) in owned_clocks:
                report.append(f"WindowVacancy49\tTimerWindow\t{path}\t{shape(path)}")
                reason = "Owned window. Constructor, vacancy and visibility checked. Clock and property closure pending"
                if path in window_clocks:
                    if shape(path) in record_windows:
                        import json
                        recipe = json.dumps(record_windows[shape(path)], ensure_ascii=True)
                        report.append(f"WindowRecord50\tTimerWindow\t{path}\t{recipe}")
                    if path in window_layouts:
                        report.append(f"WindowLayout49\tTimerWindow\t{path}\t{window_layouts[path]}")
                    report.append(f"WindowClock49\tTimerWindow\t{path}\t{window_clocks[path]}")
                    mode = "Supported"
                    reason = "Owned window. Fixed localized constructor, startup timer binding, vacancy and per-seat visibility checked. Timer binding verified through constructor journal"
        if t == "Dialog" and path in builders:
            reason = "UI-only builder and live controls"
        report.append(f"{mode}\t{t}\t{path}\t{reason}")
        rows.append((path, t, loops))
    if manual:
        raise ValueError("Unknown integer handle: " + next(iter(manual)))

    from .field_emit import slots

    from .compiler import dispatch, unit_events
    event_units = unit_events.resolve(rows, pending_units, report, fixed_triggers)
    if scripts.external_triggers:
        from .compiler.static_refs import verified_callbacks
        verified_callbacks(scripts, fixed_triggers, report, checks)
    tables = []
    # An alias array can change membership even when the map fits entirely
    # inside the trigger registry. Preserve slot order and explicit nulls.
    if expanded and any(t == "trigger" for _, t, _ in rows):
        tables = dispatch.extract(rows, source, report, fixed_triggers)
    if sum(slots(a) for _, t, a in rows if t == "trigger") > 1024:
        raise ValueError("More than 1024 trigger registrations.")
    signature = (
        (rows, sorted(pins.items()), sorted(owners.items()), sorted(absent))
        if expanded
        else rows
    )
    if empty_controls:
        signature=(signature,"empty-controls50",sorted(empty_controls))
    if expanded and scripts.camera_sites:
        signature=(signature,"camera-box49",scripts.camera_sites)
        checks.append('    if (!UMS49_CameraIO(false)) { DataTableSetString(true,"UMS.Block","Invalid camera bounds"); return false; }')
        report.append(f"CameraBounds49\t{scripts.camera_sites}\tPer-seat bounds. Initial bounds without an observed setter are estimated.")
    # A selected button is a reference into a control collection. Replaying
    # properties against the later selection would modify the wrong button.
    controls = {path.split("[")[0]: (path, dims) for path, kind, dims in rows
                if kind == "Control" and "." not in path}
    aliases = {}
    click_ids = set()
    if expanded and controls:
        from .frontend.recovery_ast import control_origins
        # GUI exports erase handle types. A selected image, for example,
        # may be declared as an ordinary int and only passed to a library.
        # Infer the destination from a proven control array, never its name.
        candidates = dict(controls)
        candidates.update({path.split("[")[0]: (path, dims) for path, kind, dims in rows
                           if kind=="int" and "." not in path and shape(path) not in boards})
        inferred = set()
        for dest, src in sorted(control_origins(source, candidates, scripts.include_names).items()):
            path=candidates[dest][0]
            if src not in controls and not (src=="EventDialogControl" and dest in controls):
                continue
            if dest not in controls:
                inferred.add(path)
            if src=="EventDialogControl":
                click_ids.add(path)
                report.append(f"EventToken\tControl\t{path}\tSame-session click ID only")
            else:
                aliases[path]=controls[src]
                report.append(f"ControlAlias\tControl\t{path}\tIndex into {src}")
        if inferred:
            for i,(path,kind,dims) in enumerate(rows):
                if path in inferred:
                    rows[i]=(path,"Control",dims)
            for i,line in enumerate(report):
                columns=line.split("\t",3)
                if len(columns)==4 and columns[1]=="int" and columns[2] in inferred:
                    report[i]=f"Partial\tControl\t{columns[2]}\tAST selection reference, depends on the owning control array"
    families=[]
    if expanded and lifecycle is not None:
        from .frontend.recovery_ast import table_schema
        declarations,families=table_schema(source)
        if declarations:
            signature=(signature,"table-literals47",declarations[:8192])
            for name,kind in declarations[:8192]:
                lifecycle.install.append(f'UMSX_DeclareTable("{name}",c_dataType{kind});')
            report.append(f"TableDeclarations\t{min(len(declarations),8192)}\tGlobal literal keys with explicit absence")
            if len(declarations)>8192:
                report.append(f"Partial\tDataTable\t{len(declarations)-8192}\tDeclaration limit, live entries only")
    if families:
        signature=(signature,"table-families47",families)
        lifecycle.install.append("ums47StaticKeys=UMSX_DeclaredCount();")
        lifecycle.capture.append("UMST47_Save();")
        lifecycle.bind(17,"UMST47_Prepare")
        report.append(f"TableFamilies\t{len(families)}\tAST global key prefixes with decimal suffixes")
    if immediate:
        signature=(signature,"eventless47",sorted(immediate.items()))
    if managed_triggers:
        signature=(signature,"trigger-factories47",sorted(managed_triggers.items()))
    if click_ids:
        signature=(signature,"event-token",sorted(click_ids))
    if aliases:
        signature=(signature,"control-alias-presence47",sorted(aliases.items()))
    sparse_defaults = {"text": "null", "int": "0", "bool": "false", "unit": "null",
                       "unitgroup": "UnitGroupEmpty()", "point": "null", "color": "umsPreviousColor47"}
    sparse = {path for path, kind, dims in rows if expanded and kind in sparse_defaults
              and slots(dims) >= 512 and path not in absent}
    color_runs = any(t=="color" and path in sparse for path,t,_ in rows)
    if sparse:
        signature = (signature, "occupancy30", sorted(sparse))
    if color_runs:
        signature = (signature, "rgba-change-mask47")
    if scripts.external_widgets:
        signature=(signature,"external-ui47",sorted(scripts.external_widgets.items()))
    if isolated:
        signature = (signature,"live-ui",sorted(isolated.items()))
    if observed:
        signature = (signature,"registered-ui",sorted(observed))
    from .compiler.widget_factory import indexed_families
    rebuild = indexed_families(rows, observed, scripts, report)
    from .compiler.dialogs import field_names, loop_repairs
    conflicts, labels = field_names(scripts, code)
    scalar = {}
    unbound_cells = {}
    if expanded and scripts.scalar_widgets:
        from .compiler.dialogs import observed_families, expand_fixed_controls
        recipes = scripts.scalar_widgets
        if scripts.loop_payloads or scripts.loop_children:
            from .compiler.dialogs import complete_row_recipes
            recipes = complete_row_recipes(rows, scripts, observed, conflicts)
        scalar = observed_families(recipes, observed, report, scripts.borrowed_controls)
        cells = scripts.observed_cells
        if cells:
            signature=(signature,"observed-cells48",sorted(cells))
        rows,unbound_cells = expand_fixed_controls(rows, observed, set(scalar) | cells)
        if scalar:
            signature=(signature,"registered-scalar47",sorted(scalar.items()))
            if scripts.delayed_siblings:
                signature=(signature,"delayed-siblings49",scripts.delayed_siblings)
                for group in scripts.delayed_siblings:
                    if all(path in scalar for path in group):
                        report.append("SiblingOrder49\t" + "\t".join(group))
    fade_rows = list(rows)
    from .compiler.dialogs import inherited_labels
    reset_labels = inherited_labels(scripts, scalar, checks, report)
    if reset_labels:
        signature=(signature, "inherited-label47", sorted(reset_labels.items()))
    if rebuild:
        # Absolute source offsets are diagnostics, not bank identifiers.
        from .compiler.widget_factory import manifest, needs_artwork
        family_plan = manifest(rebuild)
        signature=(signature,"widget-slot48",family_plan)
        for field, parent, creator, args in family_plan:
            inputs = ",".join(a for a in args if a.startswith("@")) or "-"
            report.append(f"IndexedWidget48\t{field}\t{parent or '-'}\t{creator}\t{inputs}")

    if derived:
        signature=(signature,"unit-derived47",sorted(derived.items()))
    if geometries:
        signature=(signature,"private-shapes47",sorted(geometries.items()))
    if scripts.literal_handles:
        signature=(signature,"literal-handles47",sorted(scripts.literal_handles.items()))
    if scripts.external_triggers:
        signature=(signature,"library-startup47",sorted(scripts.external_triggers.items()),sorted(scripts.session_modes.items()))
    if scripts.static_refs:
        signature=(signature,"reference-targets47",sorted(scripts.static_refs.items()))
    if bindings:
        signature=(signature,"identity47",sorted(bindings.items()))
    if expanded and any(t=="sound" for _,t,_ in rows):
        signature=(signature,"sound-ref47")
    table_visuals=bool(expanded and transformed and "void UMSV47_DataTableSetActor(" in transformed)
    visuals=expanded and (table_visuals or any(t=="actor" and shape(path) in visual_paths for path,t,_ in rows))
    if table_visuals:
        signature=(signature,"actor-table47")
        report.append("ActorTable\tactor\tProven shared factories only. Playback offsets estimated.")
    if visuals:
        signature=(signature,"visual-ref47-speed",sorted(visual_paths))
    if tables:
        signature=(signature,"trigger-tables47",tables)
    reconnect={name:key for name,key in clock_keys.items() if name in managed_triggers}
    if event_units:
        signature=(signature,"event-units47",sorted(event_units.items()))
    if reconnect:
        signature=(signature,"trigger-clocks47",sorted(reconnect.items()))
    if expanded and scripts.region_batches:
        signature=(signature,"region-batches49-bounds1",scripts.region_batches)
    if expanded and scripts.startup_regions:
        signature=(signature,"startup-regions47",scripts.startup_regions)
    if region_args:
        signature=(signature,"region-args49",sorted(region_args.items()))
    if placed_fields:
        signature=(signature,"placed-fields47",sorted(placed_fields))
    motion = scripts.motion_ids if expanded else ()
    if motion:
        signature=(signature,"placed-motion47",motion)
    if expanded and lifecycle and "UMSR47_LoadVision();" in lifecycle.restore:
        signature=(signature,"vision-cursor50")
        if transformed and "revealer UMSR47_CreatePlayableVision(" in transformed:
            signature=(signature,"playable-vision50")
            report.append("Estimated\trevealer.Bounds\tRegionPlayableMap\tSnapshot uses rectangular playable bounds")
        report.append("VisionCursor50\trevealer\tLast live source, including staged rollback")
    if expanded and transformed and "void UMSR47_SaveTableSight()" in transformed:
        signature=(signature,"vision-table47")
        report.append("VisionTable\trevealer\tDataTableSetRevealer")
    from .compiler import user_fields
    user_rows, notices = user_fields.selectors(source,data_folder) if expanded else ([], [])
    report.extend(notices)
    if user_rows:
        signature=(signature,"user-data47",user_rows)
        checks.extend(user_fields.calls(user_rows,1))
    if track_boards and any(name in code for name in ("BoardSetName","BoardItemSetBackgroundColor","libNtve_gf_ShowHideLeaderboard")):
        signature=(signature,"board-appearance50")
    if checked_boards:
        signature=(signature,"private-board47",tuple(sorted(checked_boards)))
    if owned_clocks:
        signature=(signature,"window-vacancy49",sorted(owned_clocks))
    if checked_windows:
        signature=(signature,"private-window47",tuple(sorted(checked_windows.items())))
    # Two layouts can have identical field types and dimensions but route
    # a saved slot to different controls. Validate the paths before replay.
    routes = sorted((path, sorted(frames[path])) for path, kind, _ in rows
                    if kind == "Control" and path in frames)
    if routes:
        signature = (signature, "stock-routes47", routes)
        from .verification.ui_contracts import describe_layouts
        describe_layouts(report, routes)
        from .compiler.startup_windows import static_bindings
        hooks = static_bindings(source, routes, fixed_triggers, scripts.include_names)
        # Reuse the scoped save adapter and the same three-phase packed
        # verification as isolated XML frames from included libraries.
        external_layouts.update(hooks)
        passive.update(hooks)
        for i,entry in enumerate(report):
            parts=entry.split("\t",3)
            if (parts[:2]==["Partial","Control"] and parts[2] in passive and
                    parts[3].startswith("Stock layout with 1 binding rules.")):
                report[i]=f"Supported\tControl\t{parts[2]}\tPassive XML binding. Script isolation, vacancy, path and engine type checked."

    from .compiler import shared_ui
    shared = shared_ui.bindings(source, rows, scripts, set(grids) | set(observed) | set(isolated)
                                | set(aliases) | set(frames) | set(rebuild), report) if expanded else {}
    from collections import Counter as CallbackCounts
    registrations=CallbackCounts(value[0] for value in persistent.values())
    startup_callbacks={cb for trigger,(cb,events,*_) in persistent.items()
                       if fixed_triggers.get(trigger)==cb and registrations[cb]==1
                       and events==["TriggerAddEventMapInit"]
                       and not scripts.include_names.intersection({cb,trigger,"DialogControlLastCreated",
                           "DialogLastCreated","DialogDestroy","DialogControlDestroy","DialogDestroyAll"})}
    shared_recipes = shared_ui.factories(source, shared, rows, report,
                       set(scripts.include_names) | set(scalar) | set(isolated) | set(aliases) | set(rebuild)
                       | set(grids) | set(observed) | set(frames) | set(private) | set(staged_images) | set(image_recipes),
                       startup_callbacks)
    if expanded and builders and "PlayerGroupActive" in source:
        from .compiler import active_captions
        caption_tree = shared_ui.index(source)
        dispatchable = {t:cb for t,(cb,events,*_) in persistent.items()
                        if (not events or events==["TriggerAddEventMapInit"]) and fixed_triggers.get(t)==cb
                        and registrations[cb]==1}
        once = active_captions.dispatched(caption_tree,startup_callbacks,dispatchable,scripts.include_names)
        shared_recipes = active_captions.bind(caption_tree, shared, shared_recipes, builders,
            children, rows, report, once, scripts.include_names, source, split_children)
        if shared_recipes and shared_recipes.active_captions:
            signature=(signature,"active-caption50",sorted(shared_recipes.active_captions))
    if shared:
        # Keep the existing bank signature for maps without mixed families.
        signature = (signature, "shared-ui47", sorted(shared.items()), list(shared_recipes.items()))
    paired = image_pairs.bind(paired, rows, set(observed) | set(shared) | set(private) | set(children) |
                              set(image_recipes) | set(frames) | set(isolated) | set(grids) | set(aliases),
                              scripts.include_names, report, checks)
    if paired:
        signature=(signature,"exclusive-image47",sorted(paired.items()))
    sites = []
    if presets:
        from .compiler.dialogs import bind_presets
        blocked = set(grids) | set(observed) | set(isolated) | set(aliases) | set(frames) | set(rebuild)
        sites = bind_presets(rows, presets, builders, children, blocked | set(shared) | set(image_recipes), report)
        if sites:
            signature = (signature, "window-presets47", sites)
    position_panels = {}
    stock_checks=[]
    position_links=[]
    slot_plans = {}
    if expanded and routes:
        from .compiler.stock_slots import bind as bind_slots
        slot_plans = bind_slots(source, rows, routes, fixed_triggers,
                               scripts.include_names - scripts.private_include_names,
                               report, positioned, external_layouts | passive, scripts.startup_imports)
        if slot_plans:
            signature=(signature,"stock-slots50",tuple(sorted(
                (field,plan.width,plan.kind,plan.sized,plan.cells) for field,plan in slot_plans.items())))
    positioned.intersection_update(path for path,kind,_ in rows if kind=="Control")
    if positioned:
        signature=(signature,"stock-live-layout47",tuple(sorted(positioned)))
        report.extend("StockPosition\tControl\t"+path for path in sorted(positioned))
    loop_children = loop_repairs(rows,scripts,scalar,observed,conflicts) if scalar else {}
    if loop_children:
        signature=(signature,"loop-children50",sorted(loop_children.items()))
        from .compiler.layer_rows import describe as describe_row
        for child, rec in sorted(loop_children.items()):
            report.append(describe_row(child, *rec))
    factory_positions = {key for registry in (rebuild, scalar) for key,(parent,_) in registry.items() if parent}
    factory_positions.update(loop_children)
    if factory_positions:
        signature=(signature,"owned-layout47",tuple(sorted(factory_positions)))
        report.extend("OwnedPosition\tControl\t"+key for key in sorted(factory_positions))
        positioned.update(factory_positions)
    moving_children = {key for key, row in staged_images.items() if row[6]}
    if moving_children:
        signature=(signature,"staged-placement47",tuple(sorted(moving_children)))
    if scripts.named_inputs:
        signature=(signature,"startup-areas50",scripts.region_ids,sorted(scripts.named_inputs.items()))
    if scripts.marker_clocks:
        signature=(signature,"marker-clock50",sorted(scripts.marker_clocks.items()))
    if scripts.unit_inputs:
        signature=(signature,"startup-unit50",sorted(scripts.unit_inputs.items()))
    if scripts.key_inputs:
        signature=(signature,"startup-key50",sorted(scripts.key_inputs.items()))
    if scripts.circle_events:
        signature=(signature,"event-circles47",sorted(scripts.circle_events.items()))
    if region_events:
        signature=(signature,"registered-regions47",sorted(region_events.items()))
    if player_events:
        signature=(signature,"registered-players47",sorted(player_events.items()))
    lines = [galaxy("LibraryLayout")] if grids else []
    if empty_controls:
        lines.append(galaxy("EmptyControl50"))
    if external_layouts:
        lines.append(galaxy("ExternalLayout49"))
    if passive:
        lines.append(galaxy("PassiveLayout49"))
        signature=(signature,"passive-layout49",sorted(passive))
    if transparent:
        lines.append(galaxy("TransparentLayout49"))
        signature=(signature,"transparent-layout49",sorted(transparent))
    if any({"@offsetX", "@offsetY"}.intersection(args) for _, (_, args, _) in rebuild.values()):
        lines.append(galaxy("WidgetOffsets48"))
    private_images = scripts.private_images.keys() & rebuild.keys() & factory_positions
    payloads = {marker for path,marker in scripts.loop_payloads.items() if path in loop_children}
    if "@artwork" in payloads or (rebuild and (private_images or needs_artwork(rebuild))):
        lines.append(galaxy("WidgetArtwork48"))
    if "@caption" in payloads or any({"@caption","@tint"}.intersection(args) for _, (_, args, _) in rebuild.values()):
        lines.append(galaxy("WidgetContent48"))
    hosts=local_panels.certify(scripts,rows,persistent,fixed_triggers,report,checks,lines,slot_arrays)
    startup_arrays = startup_slots.certify(slot_arrays,rows,persistent,fixed_triggers,scripts.include_names,report,checks,lines)
    if hosts:
        signature=(signature,"local-panels47",hosts)
    if startup_arrays:
        signature=(signature,"startup-arrays47",startup_arrays)
    if shared_recipes and shared_recipes.active_captions:
        lines.append(galaxy("ActiveCaption50"))
    lines.extend(body for body, _, _ in shared_recipes.values())
    if checked_boards:
        lines.extend((galaxy("PrivateBoard"), galaxy("BoardRecord50")))
    if expanded and any(t == "TimerWindow" for _, t, *_ in rows):
        lines.append(galaxy("WindowRecord49"))
    if checked_windows:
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
        from .compiler.regions import motion_runtime
        lines.append(motion_runtime(motion))
        report.append(f"PlacedMotion\tregion\t{len(motion)}\tOffsets and unit attachments, including direct native targets")

    if families:
        rules=[f'    if (UMST47_Matches(name,"{prefix}",{width})) {{ return c_dataType{kind}; }}'
               for prefix,kind,width in sorted(families,key=lambda item:-len(item[0]))]
        lines.append(galaxy("TableFamilies").replace("@families","\n".join(rules)))
    if reconnect:
        lines.append(galaxy("TriggerReconnect"))
    from .compiler import circles
    circles.register(scripts.circle_events, rows, report, checks, lines)
    if scripts.region_batches:
        from .compiler.regions import region_codes
        from .compiler.region_batches import render
        codes={k:n for k,_,n in region_codes(scripts.region_ids,scripts.startup_regions)}
        for number,batch in enumerate(scripts.region_batches,1):
            lines.append(render(number,batch,codes))
            for name,callback in batch[2].items():
                report.append(f"RegionHandler49\t{number}\t{name}\t{callback}")
            checks.append(f'    if (!UMSB49_IO{number}(1)) {{ DataTableSetString(true,"UMS.Block","Invalid shared region batch {number}"); return false; }}')
            report.append(f"RegionReplay49\t{number}\t{batch[0]}\t{len(batch[2])}")
    lines.extend(dispatch.emit(table) for table in tables)
    if any(t=="wave" and path in derived for path,t,_ in rows):
        lines.append(galaxy("WaveMembership"))
    checks.extend(dispatch.call(table,1) for table in tables)
    if visuals:
        lines.append(galaxy("ActorState"))
        if table_visuals:
            lines.append(galaxy("ActorTableState"))
    if bindings:
        from .analysis.identities import definition
        from .compiler.regions import field_regions
        lines.extend(field_regions(keys,scripts.startup_regions) if kind=="region" else definition(kind,keys)
                     for kind,keys in bindings.items())
    if expanded and scripts.camera_sites:
        lines.append(galaxy("CameraCheckpoint49"))
    if geometries:
        lines.append(galaxy("WaitShapes").replace("UMSW_","UMSF47_").replace("wait geometry","field geometry"))
        lines.append(galaxy("PrivateRegion"))
        for path, form in sorted(geometries.items()):
            if form.startswith("MixedRect49:"):
                ids=scripts.mixed_regions[path][0]
                lines.append(galaxy("MixedRect49").replace("@key",binding_key(path,"region"))
                             .replace("@ids"," || ".join(f"code=={i+2}" for i in ids)))
            if form.startswith("Union49:"):
                base, extension = form.removeprefix("Union49:").split("|")
                lines.append(galaxy("UnionRegion49").replace("@key",binding_key(path,"region"))
                             .replace("@base",base).replace("@extension",extension))
        if any(form.endswith("Attached") for form in geometries.values()):
            lines.append(galaxy("AttachedRegion"))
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
    if expanded:
        eligible = {path for path,kind,_ in rows if kind=="Dialog"}
        children = {name: pair for name, pair in children.items()
                    if pair[0] in eligible and pair[0] in builders and name not in frames
                    and name not in image_recipes}
        controls_to_bind = {path for path, kind, loops in rows if kind=="Control" and not loops}
        children = {name: pair for name, pair in children.items() if name in controls_to_bind and name not in shared}
        if scalar or rebuild:
            lines.append(galaxy("WidgetPreflight"))
        if loop_children:
            from .compiler.layer_rows import guards
            lines.extend(guards(loop_children))
        for name, (parent, body) in scalar.items():
            ident = binding_key(name, "Control" if parent else "Dialog")
            lines.append(f"void UMSX_Scalar{ident}() {{\n{body}\n}}")
        if children or image_recipes or rebuild or scalar or paired:
            lines.append(galaxy("ForgetControl"))
        control_copies.filter_families(copies,rows,private,children,scripts.include_names,shared,staged_images)
        from .compiler.dialogs import retirement
        private = retirement(lines, report, private, children, scripts.include_names)
        from .compiler.dialogs import startup_controls
        verified_controls = startup_controls(flag_controls, persistent, fixed_triggers, children, private, scripts.include_names)
        staged = {}
        if staged_images and transformed:
            from .compiler.dialogs import staged_controls
            staged = staged_controls(staged_images,scripts,persistent,fixed_triggers,children,private,flag_panels,report)
        if staged:
            moving_children.intersection_update(staged)
            if moving_children and not positioned:
                lines.append(galaxy("StockPosition"))
            positioned.update(moving_children)
            report.extend("StagedPosition\tControl\t"+key for key in sorted(moving_children))
            verified_controls.update(staged)
            lines.append(galaxy("CheckStartupImage"))
        # Named children may move after construction without the original
        # setter journal reflecting their final anchor or inherited size.
        extra_children = set(children) - positioned
        if extra_children:
            if not positioned:
                lines.append(galaxy("StockPosition"))
            positioned.update(extra_children)
            report.extend("StockPosition\tControl\t"+key for key in sorted(extra_children))
            signature = (signature, "child-placement48", sorted(extra_children))
        from .verification.ui_contracts import describe_widgets
        describe_widgets(report, children=children, builders=builders, eligible=eligible,
                         shared_recipes=shared_recipes, private=private, flag_panels=flag_panels,
                         staged=staged, verified_controls=verified_controls)
    seat_pairs={}
    if seat_candidates and transformed:
        blocked=set(observed)|set(shared)|set(isolated)|set(frames)|set(grids)|set(aliases)|set(paired)|set(builders)|set(image_recipes)
        seat_pairs=player_images.certify(seat_candidates,scripts,rows,persistent,fixed_triggers,blocked,checks,report,lines,handoffs,stock_checks)
        if seat_pairs:
            signature=(signature,"player-images48",sorted(seat_pairs.items()))
            if handoffs and handoffs.histories:
                signature=(signature,"loop-head49",sorted(handoffs.histories.items()))
            if not staged: lines.append(galaxy("CheckStartupImage"))
            if not (children or image_recipes or rebuild or scalar or paired): lines.append(galaxy("ForgetControl"))
    if private_images and not (staged or seat_pairs):
        lines.append(galaxy("CheckStartupImage"))
    specialized = set().union(shared, frames, children, private, paired, seat_pairs,
                              copies, aliases, observed, isolated, grids, rebuild, scalar, image_recipes)
    forms, checked_profiles = {}, {}
    raw = {}
    live_links = {}
    if expanded:
        live_links = live_owners.emit(source, live_fields, specialized, report, lines, rows,
                                      raw, builders, split_children, handoffs, aliases, scripts.wait_control_sites,
                                      {path for path, bindings in routes if "[" not in path and len(bindings)==1}, scripts.include_names, scripts.library_graph)
        from .compiler.dialogs import emit_constructors, label_resets
        if children:
            lines.append(galaxy("ChildPresence48"))
        from .compiler import startup_windows
        position_panels = startup_windows.positions(source, routes, positioned, fixed_triggers,
                                                     scripts.include_names - scripts.private_include_names, report)
        if position_panels:
            signature = (signature, "startup-positions48", sorted(position_panels.items()))
        if position_panels or slot_plans:
            lines.append(galaxy("StartupPosition48"))
        for field,plan in sorted(slot_plans.items()):
            lines.append(plan.render(field))
            checks.append(plan.guard(field,1))
            stock_checks.append(plan.guard(field,2))
        windows48 = startup_windows.bind(source, live_links, raw, eligible, specialized,
                                         set(scripts.include_names), builders, report)
        release_images = {name for name, (_, image) in windows48.items() if image}
        if windows48:
            signature = (signature, "startup-windows48", sorted(windows48.items()))
        from .compiler import stock_forms
        forms, checked_profiles = stock_forms.bind(source, report, eligible, specialized, live_links, raw,
                                                    builders, fixed_triggers, scripts.include_names)
        emit_constructors(lines,report,children,builders,eligible,set(paired) | release_images)
        # Reset workers call the individual child factories declared above.
        reset_parents = label_resets(lines, staged, flag_panels)
    if raw:
        if not (children or image_recipes or rebuild or scalar or paired or seat_pairs):
            lines.append(galaxy("ForgetControl"))
        if forms:
            members = {name for group in forms.values() for name in group}
            private.update(retirement(lines, report, forms, members, scripts.include_names))
            signature = (signature, "ordered-forms49", sorted(forms.items()))
        lines.append(galaxy("LiveControl48"))
        # Sample actual per-player geometry, then check it only after
        # refresh has rebound every relative control in the new session.
        if not positioned:
            lines.append(galaxy("StockPosition"))
        positioned.update(raw)
        report.extend("StockPosition\tControl\t"+path for path in sorted(raw))
        split = sorted((child, live_links[child]) for child in raw if live_links[child] in builders)
        signature = (signature, "live-children-layout48", sorted(raw.items()))
        intervals = tuple(row for row in report if row.startswith("CellRange48\t"))
        if intervals:
            signature = (signature, "cell-ranges48", intervals)
        if split:
            signature = (signature, "split-children48", split)
    # Identical declarations can route a button to different windows.
    # Fingerprint resolved globals and axes, never scratch names or offsets.
    displaced = handoffs.counts if handoffs is not None else {}
    from .verification import decorations
    profiles = decorations.bind(source, report, raw, live_links, displaced, scripts.include_names)
    from .analysis.ui_graph import build as build_ui_graph
    graph = build_ui_graph(rows, live_links, raw, set(builders) | specialized if expanded else set(), report)
    graph.stock_slots=slot_plans
    if handoffs:
        graph.player_heads.update(handoffs.histories)
    verified_windows=shared_recipes.windows if shared_recipes else set()
    if graph.edges or verified_windows:
        lines.append(galaxy("WindowGraph49"))
    if verified_windows:
        signature=(signature,"shared-window49",sorted(verified_windows),sorted(shared_recipes.retired))
        for path,_,dims in rows:
            if path in verified_windows:
                width=int(dims[0][1])
                lines.append(galaxy("SharedWindow49").replace("@key",binding_key(path,"Dialog"))
                             .replace("@width",str(width)).replace("@limit",str(1<<width))
                             .replace("@root",path.removesuffix("[i0]")))
    profiles.update(checked_profiles)
    if profiles:
        lines.append(galaxy("Decoration49"))
    # Delayed event choices can target a reconstructed child even when
    # no independent live-control arrays exist in this script.
    if expanded and (live_links or children):
        from .compiler import delayed_clicks
        graph.delayed_clicks = delayed_clicks.collect(source, rows, fixed_triggers, scripts.include_names, report)
        if graph.delayed_clicks:
            signature = (signature, "delayed-clicks49", sorted(graph.delayed_clicks.items()))
            delayed_clicks.emit(lines, checks, stock_checks, graph.delayed_clicks)
            report[:] = [r.replace("Same-session click ID only","Event choice rebound after layout")
                         if r.startswith("EventToken\t") and r.split("\t")[2] in graph.delayed_clicks else r for r in report]
    if live_links:
        from .verification.ui_contracts import describe_live_controls
        describe_live_controls(report, live_links, raw, displaced)
        from .verification import click_routes
        click_routes.describe(source, fixed_triggers, raw, report, set(graph.edges) |
                              {r.split("\t")[2] for r in report if r.startswith(("ProjectedChild48\t","SplitChild48\t"))})
        decorations.describe(report, profiles)
        from .verification import graph_controls
        from .analysis.fixed_meters import fixed_links, METER
        from .frontend.recovery_ast import index as widget_index
        facts = widget_index(source)["widgets"]
        if facts.get("fixedLinks"):
            dims = {p:d for p,_,d in rows}
            for field, literal in fixed_links(facts, live_links, dims).values():
                if field in graph.edges and field not in displaced and raw.get(field)==METER:
                    graph.fixed_meters[field] = literal
        graph.selection_sources = {dest: target for dest, (target, _) in aliases.items()
                                   if target in live_links and target in raw and target not in displaced}
        graph_controls.describe(source, report, graph, raw, displaced, scripts.include_names,
                                {name: rules[0][2] for name, rules in routes if name in positioned
                                 and len(rules)==1 and not rules[0][0] and rules[0][1]=="c_triggerControlTypePanel"})
        if graph.fixed_meters:
            # The same declaration can select another cell in a later map
            # revision. Reject the old layout before touching live controls.
            signature = (signature, "fixed-meters50", sorted(graph.fixed_meters.items()))
        if graph.layout_groups:
            signature = (signature, "layout-groups50", tuple(graph.layout_groups.items()))
    if expanded and observed:
        for path, kind, _ in rows:
            if kind != "Dialog" or path not in observed or path not in scalar and path not in rebuild:
                continue
            effects = scripts.registered_windows.get(shape(path))
            if effects and not (scalar.get(path) or rebuild[path])[0]:
                graph.registered_windows[path] = effects
        if graph.registered_windows:
            signature = (signature, "window-empty49", sorted(graph.registered_windows))
            lines.append(galaxy("RegisteredWindow49"))
    if observed and factory_positions:
        from .analysis.registered_effects import registered_profiles
        from .verification.graph_controls import covered_operations
        graph.registered = registered_profiles(rows, scripts, scalar, rebuild, factory_positions, covered_operations, fixed_triggers, report, loop_children=loop_children)
    if expanded:
        from .verification.graph_controls import built_controls
        if children:
            from .verification.click_routes import describe_children
            describe_children(source, fixed_triggers, children, report)
        built_controls(source, report, graph, raw, children, scripts.include_names,
                       scripts.staged_bindings, fixed_triggers, rows, ui_excluded=displaced)
        certified_decorations = {r.split("\t")[2] for r in report if r.startswith("CursorStartup49\t")} & profiles.keys()
        for entry in tuple(report):
            if entry.startswith("CursorGuard49\t"):
                _,_,child,parent=entry.split("\t")
                if child in certified_decorations or (child in graph.built and graph.built[child][2]=="Raw48"):
                    graph.cursor_owners[child]=parent
                    report.append(f"CursorOwner49\tControl\t{child}\t{parent}")
        from .verification import window_art
        art_recipes = {}
        for parent in sorted((art_windows & private & builders.keys() & eligible) - graph.windows.keys()):
            graph.private_windows[parent]=()
            if handoffs is not None and handoffs.bind_art(parent):
                graph.art_history.add(parent)
                report.append(f"ArtHistory49\tDialog\t{parent}")
            art_recipes[parent] = window_art.describe(parent, builders[parent])
            report.append(f"ArtWindow49\tDialog\t{parent}\t{art_recipes[parent]}")
        if graph.art_history and graph.art_history==art_windows:
            from .compiler.art_order import certify
            certify(report, graph.art_history)
        if art_recipes:
            signature = (signature, "window-art49", sorted(art_recipes.items()))
        for parent,members in closed_windows.items():
            if parent not in private or len(members)!=1 or members[0] not in graph.inherited_labels:
                continue
            row=f"Partial\tDialog\t{parent}\tUI-only builder and live controls"
            if row not in report or parent not in builders:
                continue
            child=members[0]
            graph.private_windows[parent]=(child,)
            report[report.index(row)]=f"Supported\tDialog\t{parent}\tPrivate window with staged child. Lifetime, visibility and flags checked."
            report.append(f"PrivateWindow49\tDialog\t{parent}\t{child}")
        if children:
            from .compiler import selector_arrays
            selector_arrays.bind(source, rows, scripts, fixed_triggers, children, graph, report,
                                 specialized | live_links.keys() | graph.delayed_clicks.keys())
            if graph.selectors:
                signature = (signature, "selector-arrays49", sorted(graph.selectors.items()))
                selector_arrays.emit(graph.selectors, lines, checks, stock_checks)
            if graph.selectors or closed_windows:
                selector_arrays.bind_windows(selector_windows, graph, builders, private, children, rows,
                                             scripts, report, lines, closed_windows)
        if (graph.cursor_owners or graph.private_windows) and not (graph.edges or verified_windows):
            lines.append(galaxy("WindowGraph49"))
        if graph.art_history:
            lines.append(galaxy("FixedWindow49"))
            from .compiler import art_order
            lines.append(art_order.history(graph.art_history))
            for parent in sorted(graph.art_history):
                lines.append(galaxy("ArtPrepare49").replace("@key",binding_key(parent,"Dialog"))
                             .replace("@owner",parent))
            if len(graph.art_history)>1:
                lines.append(art_order.order(graph.art_history))
                checks.append("    if (!UMSF49_ArtOrder(1)) { return false; }")
                signature=(signature,"art-order49",sorted(graph.art_history))
            signature=(signature,"art-history49",sorted(graph.art_history))
        if graph.private_windows:
            lines.append(galaxy("PrivateWindow49"))
            signature=(signature,"private-window49",sorted(graph.private_windows.items()))
        if graph.cursor_owners:
            lines.append(galaxy("CursorOwner49"))
            signature=(signature,"cursor-owner49",sorted(graph.cursor_owners.items()))
        if graph.windows or (graph.built and builders):
            from .compiler.fixed_windows import bind as bind_fixed_windows, check_window_slots
            graph.fixed_windows = bind_fixed_windows(source, graph, report, fixed_triggers,
                                                     scripts.include_names, rows, lines, builders, clock_keys)
            if graph.fixed_windows and not (graph.edges or verified_windows or graph.cursor_owners or graph.private_windows):
                lines.append(galaxy("WindowGraph49"))
            check_window_slots(rows, graph.windows.keys() | graph.fixed_windows.keys(), checks, report)
            if graph.fixed_windows or graph.atomic_windows:
                if graph.atomic_windows:
                    lines.append(galaxy("AtomicWindow50"))
                    signature = (signature,"atomic-window50",sorted(graph.atomic_windows.items()))
                    if graph.once_windows:
                        signature = (signature, "once-window50", sorted(graph.once_windows.items()))
                if not graph.art_history:
                    lines.append(galaxy("FixedWindow49"))
                if graph.fixed_cells or graph.atomic_windows:
                    lines.append(galaxy("FixedCell49"))
                    signature=(signature,"fixed-cells49",sorted(graph.fixed_cells.items()))
                signature = (signature,"fixed-surface49",sorted(graph.fixed_windows.items()))
        if graph.inherited_labels:
            lines.append(galaxy("StagedInheritance49"))
            signature=(signature,"inherited-label49",sorted(graph.inherited_labels))
        if any(r.startswith("BranchOwner49\t") for r in report) and "umsBranchRepair49" not in scripts.roots:
            from .compiler.branch_factories import bind_order
            from .frontend.recovery_ast import index as branch_index
            bind_order(branch_index(source)["widgets"], graph, report, rows, set(displaced))
            if graph.branch_runs:
                signature=(signature,"branch-order49",graph.branch_runs)
    if shared and graph.built:
        from .compiler import attached_buttons
        from .frontend.recovery_ast import index as attached_index
        attached_buttons.bind(attached_index(source), shared, shared_recipes, graph, builders,
                              startup_callbacks, scripts.include_names, report, lines, rows)
        if shared_recipes.attached:
            signature=(signature,"attached-buttons50",[(path, owner, shared_recipes[path])
                       for path,owner in shared_recipes.attached.items()])
    if shared:
        checks.extend(shared_ui.transfer(path, t, loops, "Check", False, shared_recipes)
                      for path, t, loops in rows if path in shared)
    if shared_recipes and (shared_recipes.raw_buttons or shared_recipes.native_labels):
        signature=(signature,"shared-native49",sorted(shared_recipes.raw_buttons),sorted(shared_recipes.native_labels))
    if shared_recipes and shared_recipes.edits:
        signature=(signature,"shared-edit49",sorted(shared_recipes.edits))
    if shared_recipes and shared_recipes.broadcast_buttons:
        signature=(signature,"broadcast-buttons50",sorted(shared_recipes.broadcast_buttons))
    if shared_recipes and (shared_recipes.broadcast_buttons or shared_recipes.seat_captions or shared_recipes.lists or shared_recipes.edits or shared_recipes.artwork or shared_recipes.raw_buttons or shared_recipes.native_labels):
        if not any("void UMSL47_ForgetControl(" in line for line in lines):
            lines.append(galaxy("ForgetControl"))
        signature=(signature,"shared-artwork49",sorted(shared_recipes.artwork.items()))
    if shared_recipes and shared_recipes.stock and not positioned:
        lines.append(galaxy("StockPosition"))
    if graph.profiles or graph.registered or graph.built or (shared_recipes and shared_recipes.stock):
        lines.append(galaxy("GraphControl49"))
    if shared_recipes and shared_recipes.seat_captions:
        signature=(signature,"shared-seat-caption50",sorted(shared_recipes.seat_captions))
        lines.append(galaxy("SharedSeatCaption50"))
    if shared_recipes and shared_recipes.lists:
        signature=(signature,"shared-list50",sorted(shared_recipes.lists.items()))
        for field,(kind,count) in sorted(shared_recipes.lists.items()):
            lines.append(galaxy("SharedList50").replace("@key",binding_key(field,"Control"))
                         .replace("@kind",kind).replace("@rows",str(count)))
    if (shared_recipes and shared_recipes.lists) or any(row.startswith("RegisteredRows50\t") for row in report):
        lines.append(galaxy("RegisteredList50"))
    if graph.panel_routes:
        lines.append(galaxy("PanelAnchor49"))
    if graph.samples:
        lines.append(galaxy("StockSample49"))
        signature = (signature, "stock-samples49", sorted(graph.samples.items()))
    if displaced:
        lines.append(galaxy("DisplacedControls48"))
        if graph.profiles.intersection(displaced):
            lines.append(galaxy("GraphHistory49"))
        signature = (signature, "displaced48", sorted(displaced.items()))
        for path, count in sorted(displaced.items()):
            report.append(f"Displaced48\tControl\t{path}\t{live_links[path]}\t{count}")
    if live_links:
        signature = (signature, "live-owners48", sorted(live_links.items()))
    from .compiler.selections import compile_selections
    pages = {}
    if expanded and graph.windows:
        from .compiler.selections import dialog_pages
        pages = dialog_pages(source, rows, graph.windows, scripts.include_names, report)
    if pages:
        signature = (signature, "dialog-selections50", sorted(pages.items()))
    selections = compile_selections(aliases, live_links, lines, report, raw, pages)
    if selections:
        from .compiler.selections import certify_selections
        certify_selections(selections, rows, report, lines, stock_checks)
        signature = (signature, "selection-peers48", sorted(selections.items()))
    seat_children={value[0] for value in seat_pairs.values()}
    if copies:
        signature=control_copies.certify(copies,staged,signature,report,checks)
    if expanded and builders:
        from .compiler.image_cells import bind
        graph.image_cells = bind(source, scripts, fixed_triggers, builders.keys() & eligible,
                                 rows, report, specialized | live_links.keys() | positioned, conflicts)
        if graph.image_cells:
            from .compiler.image_cells import bind_sequences, closed_arrays
            graph.image_sequences = bind_sequences(graph, scripts.staged_bindings, report, checks)
            graph.image_defaults = closed_arrays(source, graph, scripts, fixed_triggers,
                                                  startup_callbacks, rows, report)
            signature = (signature, "checked-image-cells50-v2", sorted(graph.image_cells.items()),
                         sorted(graph.image_sequences.items()))
            if graph.image_defaults:
                from .compiler.image_cells import bind_windows
                bind_windows(source, graph, scripts, fixed_triggers, private, children, report, lines)
                if graph.image_windows:
                    for template, marker in (("WindowGraph49", "bool UMSF49_WindowRecord("),
                                             ("PrivateWindow49", "bool UMSF49_PrivateRecord(")):
                        if not any(marker in line for line in lines):
                            lines.append(galaxy(template))
                    lines.append(galaxy("ImageWindow50"))
                    signature = (signature, "staged-image-windows50", sorted(graph.image_windows))
                signature = (signature, "frozen-image-slots50", sorted(graph.image_defaults.items()))
            if not any("void UMSL47_ForgetControl(" in line for line in lines):
                lines.append(galaxy("ForgetControl"))
            if not any("void UMSX_StockPosition47(" in line for line in lines):
                lines.append(galaxy("StockPosition"))
            if not any("bool UMSF49_Built(" in line for line in lines):
                lines.append(galaxy("GraphControl49"))
            lines.append(galaxy("ImageCell50"))
    if expanded and builders:
        from .compiler.builder_surfaces import bind as bind_builder_surfaces
        bind_builder_surfaces(graph, rows, builders, report, lines, checks)
        if conditional or retained:
            from .compiler.builder_surfaces import bind_conditional
            certified = bind_conditional(conditional, graph, private, children, scripts.include_names,
                                         report, fixed_triggers, lines, checks, retained=retained, builders=builders)
            if certified:
                signature=(signature,"conditional-builder50",sorted(certified.items()))
                from .compiler.family_history import bind as bind_history
                histories=bind_history(graph,certified,retained,handoffs,report,lines,checks,builders)
                if histories:
                    signature=(signature,"family-history50-v2",histories)
    from . import field_emit as emit
    from .compiler.widget_slots import bind_panels, resolve_slots
    widget_slots = resolve_slots(fade_rows, scripts, observed, isolated, unbound_cells, scalar)
    panel_plans = bind_panels(fade_rows,scripts,widget_slots,conflicts,report)
    if panel_plans:
        if not any("void UMSL47_ForgetControl(" in line for line in lines):
            lines.append(galaxy("ForgetControl"))
        from .compiler.widget_slots import panel_checks
        lines.extend((galaxy("PanelRepair49"), galaxy("PanelAudit50"), galaxy("PanelSeats50")))
        panel_checks(fade_rows, widget_slots, checks, stock_checks, position_links)
        from .compiler import panel_shells
        graph.panel_shells = panel_shells.emit(scripts,widget_slots,isolated,conflicts,lines,report,checks,stock_checks,fade_rows)
        if graph.panel_shells:
            signature = (signature, "panel-shell50", sorted(graph.panel_shells.items()))
        signature = (signature, "panel-audit50", sorted(
            (path, slot.root_dialog, slot.panel, slot.ordinal)
            for path, slot in widget_slots.items() if slot.panel or slot.root_dialog))
    schema = hashlib.sha256(repr(signature).encode()).hexdigest()[:16]
    emit.transfer(lines,
        emit.FieldLayout(
            rows=rows, expanded=expanded, revision=revision, schema=schema,
            index_controls=index_controls, color_runs=color_runs, sparse=sparse,
            sparse_defaults=sparse_defaults, absent=absent, derived=derived, conflicts=conflicts,
            labels=labels, user_rows=user_rows, scripts=scripts, source=source,
        ),
        emit.UiBindings(
            shared_recipes=shared_recipes, aliases=selections, isolated_io=isolated_io, hosts=hosts,
            startup_arrays=startup_arrays, sites=sites, copies=copies,
            seat_children=seat_children, shared=shared, image_recipes=image_recipes, grids=grids,
            isolated=isolated, observed=observed, dormant=dormant, empty_controls=empty_controls, click_ids=click_ids,
            widget_slots=widget_slots, unbound_cells=unbound_cells, rebuild=rebuild, scalar=scalar, loop_children=loop_children,
            factory_positions=factory_positions, reset_labels=reset_labels, children=children,
            staged=(staged if expanded else {}), frames=frames, external_layouts=external_layouts, passive=passive, transparent=transparent, seat_pairs=seat_pairs,
            paired=paired, builders=builders, private=private,
            reset_parents=(reset_parents if expanded else {}), positioned=positioned,
            position_panels=position_panels,
            live_links=live_links, raw_controls=raw, graph=graph, decorations=profiles, displaced=displaced,
        ),
        emit.WorldBindings(
            motion=motion, visuals=visuals, visual_paths=visual_paths,
            table_visuals=table_visuals, track_boards=track_boards, cinema=cinema, ai=ai,
            geometries=geometries, bindings=bindings, placed_fields=placed_fields,
            startup_fields=startup_fields, region_args=region_args, private_timers=private_timers,
            retire_timers=retire_timers, direct_windows=direct_windows, windows=windows, owned_windows=owned_clocks, window_clocks=window_clocks,
            checked_windows=checked_windows, startup_timers=startup_timers, boards=boards,
            checked_boards=checked_boards, goals=goals, destroyed_all=destroyed_all,
        ),
        emit.EventBindings(
            tables=tables, fixed_triggers=fixed_triggers, managed_triggers=managed_triggers,
            range_points=range_points, player_events=player_events, region_events=region_events,
            immediate=immediate, reconnect=reconnect, tick_triggers=tick_triggers,
            event_units=event_units,
        ),
        emit.FieldOutput(
            checks=checks, report=report, position_links=position_links,
            stock_checks=stock_checks,
        ),
    )
    counts = [
        sum(row.startswith(mode + "\t") for row in report)
        for mode in ("Supported", "Partial", "Unsupported", "Unstable")
    ]
    summary = "Fields   {} supported   {} partial   {} skipped   {} unstable".format(
        *counts
    )
    if expanded:
        # A check may come from any emitter, including nested array claims.
        # Derive the local index set once instead of maintaining two partial
        # lists of emitters which silently miss newly added array families.
        check_rank=max((len(dims) for _,_,dims in rows), default=0)
        prepare=galaxy("PrepareUI")
        if stock_checks:
            dims=check_rank
            if shared_recipes and shared_recipes.stock:
                dims=max(dims,1)
            declarations=["    string k;"] + [f"    int i{i};" for i in range(dims)]
            if shared_recipes and shared_recipes.stock:
                declarations.extend(["    int p;", "    int mask;"])
            prepare=prepare.replace("    if (!runActions)", "\n".join(declarations)+"\n    if (!runActions)")
            if labels:
                stock_checks=[re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),x).replace("@global@","") for x in stock_checks]
                prepare=re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),prepare)
        if prepare.count("    // @stock_checks") != 1:
            raise ValueError("Expected one UI readback insertion point")
        prepare=prepare.replace("    // @stock_checks","\n".join(stock_checks))
        lines.append(prepare)
        lines = [
            x.replace("void UMS_AutoPrepare()", "void UMS_AutoPrepareFields()")
            for x in lines
        ]
    if expanded and lifecycle and "UMSR47_LoadVision();" in lifecycle.restore:
        checks.append('        if (!UMSR47_ValidateVision()) { DataTableSetString(true,"UMS.Block","Invalid vision snapshot"); return false; }')
        report.append("VisionPreflight50\trevealer\tSparse bindings, geometry, owner and shared table")
    callbacks = lifecycle if lifecycle is not None else Lifecycle()
    if expanded:
        lines.extend(
            [
                "// Reject changed fields before the world is touched or a backup is chosen.",
                "bool UMS_AutoCheckFields(bool testConds,bool runActions) {",
                *(["    int p;", "    int mask;"] if shared else (["    int mask;"] if scripts.static_refs else [])),
                *(["    string k;"] + [f"    int i{i};" for i in range(check_rank)] if checks else []),
                *([f'    if (runActions && UMS_LoadString("MapRevision42")!="" && UMS_LoadString("MapRevision42")!="{revision}") {{',
                   '        DataTableSetString(true,"UMS.Block","Different map revision"); return false;',
                   '    }'] if revision else []),
                f'    if (runActions && UMS_LoadString("Bindings19")!="{schema}") {{',
                '        DataTableSetString(true,"UMS.Block","Incompatible map field layout");',
                "        return false;",
                "    }",
                *(['    if (runActions && !UMSF47_RegionMotion(1)) { DataTableSetString(true,"UMS.Block","Invalid placed region snapshot"); return false; }'] if motion else []),
                *(["    if (runActions) {"] + checks + ["    }"] if checks else []),
                "    return true;",
                "}",
            ]
        )
        callbacks.bind(24, "UMS_AutoCheckFields")
    if expanded:
        from .verification.ui_contracts import describe_registered_widgets
        describe_registered_widgets(report)
        if graph.registered_windows:
            from .verification.registered_controls import describe_windows
            describe_windows(report, graph.registered_windows)
        if graph.registered:
            from .verification.registered_controls import describe
            describe(report, graph.registered)
        for key in sorted(private_images):
            report.append(f"IndexedImageCheck49\tControl\t{key}\t{scripts.private_images[key]}")
        from .analysis.object_registry import describe_partial
        describe_partial(source, report, scripts.source_evidence)
        from .compiler import widget_fades
        widget_fades.emit(lines, callbacks, report, fade_rows, observed, isolated, scripts.external_widgets,
                          widget_slots, set(scalar) | set(rebuild), unbound_cells, grids)
    if cinema:
        callbacks.bind(21, "UMS_FilmHold")
        callbacks.bind(22, "UMS_FilmReleaseHold")
        callbacks.install.append('UMS_OnLoaded(TriggerCreate("UMS_FilmResume"));')
    template = galaxy("Lifecycle")
    lines.append(template if lifecycle is not None else callbacks.render(template))
    # Omit unused local variables from small adapters.
    for index, line in enumerate(lines):
        if line.startswith("void UMS_Auto") and line.endswith("() {"):
            end = lines.index("}", index + 1)
            for j in range(index + 1, end):
                local = re.fullmatch(r"    (?:int|string) (\w+);", lines[j])
                if local and not re.search(
                    r"\b" + local[1] + r"\b", " ".join(lines[j + 1 : end])
                ):
                    lines[j] = ""
    adapter="\n".join(lines).replace("@FIELDS", summary)
    from .frontend.recovery_ast import verify_worker
    if lifecycle is None:
        verify_worker(adapter)
    return adapter, "\n".join(report) + "\n"
