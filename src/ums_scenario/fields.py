"""Generate typed checkpoint readers, writers and UI bindings."""

import hashlib
import re

from .analysis.ownership import ownership
from .analysis.globals import ScriptState
from .analysis.field_names import library_credential, named_variables
from .compiler import live_owners, image_pairs, startup_slots, local_panels, player_images
from .compiler.dialogs import project_families as dialog_families, dialog_templates, dialog_projection
from .compiler.window_templates import window_templates
from .compiler.startup_windows import layout_recipes
from .presentation import binding_key
from .source import (
    PATH,
    UI,
    clean,
    discover,
    fields,
    read,
    shape,
    symbol,
)
from .templates import galaxy

# Public aliases retained for the scenario entry point and AI worker generator.
from .compiler.runtime_modules import AI_STATE, AI_WAVES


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
    from .compiler.window_templates import WindowPlan
    scripts = scripts or ScriptState()
    timer_ui = WindowPlan(source, scripts, expanded)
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
    window_inputs = {}
    builders, children, private = dialog_families(
        source, flag_controls, flag_panels, staged_images, scripts.include_names,
        presets, slot_arrays, scripts.local_panels, copies, seat_candidates,
        split_children, closed_windows, selector_windows, art_windows, conditional,
        retained, scripts.scroll_labels, inputs=window_inputs,
    ) if expanded else ({}, {}, {})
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
    member_goals = {}
    if expanded:
        from .frontend.recovery_ast import owned_objectives, objective_members
        goals.update(owned_objectives(source))
        member_goals = {name: proof for name, *proof in objective_members(source, scripts.include_names)}
        goals.update(member_goals)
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
    dynamic_regions = set()
    placed_fields=set()
    region_args = {}
    region_sources = {}
    if expanded and scripts.startup_regions:
        from .compiler.regions import region_codes
        targets = {k:n for k,recipe,n in region_codes(scripts.region_ids,scripts.startup_regions)
                   if k not in scripts.mutable_geometry and not str(recipe).startswith("Batch49:")}
        for name, fn, refs in scripts.region_arguments:
            if refs and set(refs) <= targets.keys() and len(refs) <= 64:
                region_sources[name] = (fn, tuple(targets[r] for r in refs))
    # Wait frames already own numeric keys from this ordered table. Transfer
    # only serialization to the union listener, never renumber later entries.
    startup_fields={k:v for k,v in scripts.startup_regions
                    if k not in scripts.union_events and not str(v).startswith("Batch49:")}
    batch_handlers={name:callback for _,_,handlers in scripts.region_batches for name,callback in handlers.items()}
    for group in (scripts.union_events, scripts.local_events):
        batch_handlers.update({plan[0]:plan[1] for plan in group.values()})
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
                                    region_events=region_events, unused_actions=scripts.unused_actions, screen_callbacks=scripts.screen_callbacks) if expanded else {}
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
        if not set(targets)<=startup_timers or set(targets).intersection(timer_ui.retired):
            persistent.pop(listener, None)
    timer_ui.bind(startup_timers)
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
    from .compiler import field_inventory as inventory
    decl = inventory.Declarations(
        source=source, code=code, expanded=expanded, scripts=scripts, script_paths=script_paths,
        named=named, pins=pins, unused=unused, other=other, owners=owners, hints=hints, stock=stock,
        managed_fields=managed_fields, unit_fields=unit_fields, manual=manual,
    )
    life = inventory.Lifetime(
        destroyed=destroyed, destroyed_all=destroyed_all, empty_handles=empty_handles,
        reset_members=reset_members, goals=goals, member_goals=member_goals, visual_paths=visual_paths,
        startup_timers=startup_timers, timer_ui=timer_ui, boards=boards, retiring_boards=retiring_boards,
        checked_boards=checked_boards, cinema=cinema,
    )
    events_plan = inventory.Subscriptions(
        persistent=persistent, factories=factories, timer_filters=timer_filters,
        batch_handlers=batch_handlers, clock_keys=clock_keys, range_points=range_points,
        region_events=region_events, player_events=player_events,
    )
    widgets = inventory.Widgets(
        ui_retirement=ui_retirement, art_windows=art_windows, builders=builders, private=private,
        shell_claims=shell_claims, image_recipes=image_recipes,
    )
    regions = inventory.Regions(
        startup_fields=startup_fields, batch_fields=batch_fields, handoffs=handoffs,
    )
    out = inventory.Inventory(
        report=report, rows=rows, absent=absent, derived=derived, fixed_triggers=fixed_triggers,
        immediate=immediate, pending_units=pending_units, tick_triggers=tick_triggers,
        managed_triggers=managed_triggers, isolated=isolated, live_fields=live_fields, dormant=dormant,
        empty_controls=empty_controls, observed=observed, grids=grids, bindings=bindings,
        geometries=geometries, region_args=region_args, region_sources=region_sources,
        placed_fields=placed_fields, dynamic_regions=dynamic_regions,
    )
    for path, t, loops in gui_rows + scripts.rows:
        if inventory.skip_declaration(path, t, loops, decl, out):
            continue
        if t == "int":
            t = "Control" if path in stock else hints.get(shape(path), t)
            for name in list(manual):
                if shape(name) == shape(path):
                    t = manual.pop(name)
        managed = (
            expanded
            and t == "Objective"
            and shape(path) in goals
            and t not in destroyed_all
        )
        if inventory.skip_handle(path, t, loops, managed, decl, life, out):
            continue
        if t == "trigger" and inventory.trigger(path, t, loops, decl, events_plan, out):
            continue
        if inventory.widget(path, t, loops, decl, widgets, out):
            continue
        if inventory.region_or_identity(path, t, loops, decl, regions, out):
            continue
        inventory.value(path, t, loops, managed, decl, life, widgets, out)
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
    from .compiler.shape_families import bind as bind_areas
    from .compiler.scope_areas import bind as bind_scopes
    from .compiler.regions import pending_verdicts
    region_claims = pending_verdicts(report, dynamic_regions)
    bind_scopes(scripts.scope_regions, rows, report, region_claims, geometries)
    area_slots = bind_areas(scripts.shape_families, rows, report, region_claims, geometries)
    if geometries:
        signature=(signature,"private-shapes47",sorted(geometries.items()))
        for path in sorted(geometries.keys() & scripts.rectangle_candidates.keys()):
            signature = signature, "rectangle-witness50", path, scripts.rectangle_candidates[path][2]
    if scripts.literal_handles:
        signature=(signature,"literal-handles47",sorted(scripts.literal_handles.items()))
    if scripts.external_triggers:
        signature=(signature,"library-startup47",sorted(scripts.external_triggers.items()),sorted(scripts.session_modes.items()))
    if scripts.area_aliases:
        signature=(signature,"region-alias50",sorted(scripts.area_aliases))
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
        # Creation order belongs to runtime replay. Keep the compatible
        # on-disk schema in the original canonical field order.
        batches=[(guard,ops,dict(sorted(handlers.items()))) for guard,ops,handlers in scripts.region_batches]
        signature=(signature,"region-batches49-bounds1",batches)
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
        from .analysis.vision_grids import describe as describe_vision
        describe_vision(scripts.vision_grids, report, scripts.vision_recipes)
        signature=(signature,"vision-cursor50")
        if "UMSR50_SaveDurations();" in lifecycle.capture:
            signature=(signature,"vision-durations50")
            report.append("VisionDuration50\trevealer\tPrivate revealers, permanent or timed, without cliff checks")
            report.append("Estimated\tVisibility.Duration\tVisRevealArea\tSimulation tick resolution. Playable bounds use a rectangle.")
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
    if timer_ui.owned:
        signature=(signature,"window-vacancy49",sorted(timer_ui.owned))
    if timer_ui.checked:
        signature=(signature,"private-window47",tuple(sorted(timer_ui.checked.items())))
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
    dispatchable = {t:cb for t,(cb,events,*_) in persistent.items()
                    if (not events or events==["TriggerAddEventMapInit"]) and fixed_triggers.get(t)==cb
                    and registrations[cb]==1}
    shared_recipes = shared_ui.factories(source, shared, rows, report,
                       set(scripts.include_names) | set(scalar) | set(isolated) | set(aliases) | set(rebuild)
                       | set(grids) | set(observed) | set(frames) | set(private) | set(staged_images) | set(image_recipes),
                       startup_callbacks)
    if expanded and builders and "PlayerGroupActive" in source:
        from .compiler import active_captions
        caption_tree = shared_ui.index(source)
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
        positioned.update(paired.values())
        signature=(signature,"exclusive-image50",sorted(paired.items()))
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
    surface_plans = {}
    parts = []
    if expanded and routes:
        from .compiler import panel_surfaces
        surface_plans = panel_surfaces.bind(source, routes, data_folder, report, startup_callbacks,
                                            dispatchable, scripts.include_names, positioned)
        if surface_plans:
            signature=(signature,"panel-surface50",sorted(surface_plans.items()))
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
    ages = scripts.clock_ages if expanded else {}
    if ages:
        signature = (signature, "external-clock-age50", sorted(ages.items()))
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
    if ages:
        lines.append(galaxy("ClockAge50"))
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
    from .compiler import runtime_modules
    runtime_modules.emit_helpers(
        lines, rows, report, expanded=expanded, scripts=scripts, absent=absent,
        checked_boards=checked_boards, timer_ui=timer_ui, factory_positions=factory_positions,
        positioned=positioned, user_rows=user_rows, motion=motion, families=families, reconnect=reconnect,
    )
    signature = runtime_modules.emit_event_tables(
        lines, rows, report, checks, signature, scripts, tables, derived,
    )
    isolated_io, ai = runtime_modules.emit_world(
        lines, rows, report, expanded=expanded, scripts=scripts, visuals=visuals,
        table_visuals=table_visuals, bindings=bindings, geometries=geometries,
        area_slots=area_slots, isolated=isolated, observed=observed, reset_labels=reset_labels,
        code=code, cinema=cinema,
    )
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
    cursor_tree = None
    if expanded:
        from .analysis.dialog_roots import linked_tree
        cursor_tree = linked_tree(source, scripts.library_graph, scripts.include_names, report)
        live_links = live_owners.emit(source, live_fields, specialized, report, lines, rows,
                                      raw, builders, split_children, handoffs, aliases, scripts.wait_control_sites,
                                      {path for path, bindings in routes if "[" not in path and len(bindings)==1}, scripts.include_names, scripts.library_graph, cursor_tree)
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
        if slot_plans and position_panels:
            from .compiler.stock_parts import bind as bind_parts
            parts = bind_parts(source, rows, position_panels, slot_plans, fixed_triggers,
                               scripts.include_names - scripts.private_include_names, scripts.startup_imports,
                               report, checks, stock_checks)
            if parts:
                signature = (signature, "stock-parts50", tuple(parts))
        windows48 = startup_windows.bind(source, live_links, raw, eligible, specialized,
                                         set(scripts.include_names), builders, report)
        release_images = {name for name, (_, image) in windows48.items() if image}
        if windows48:
            signature = (signature, "startup-windows48", sorted(windows48.items()))
        from .compiler import stock_forms
        forms, checked_profiles = stock_forms.bind(source, report, eligible, specialized, live_links, raw,
                                                    builders, fixed_triggers, scripts.include_names)
        emit_constructors(lines,report,children,builders,eligible,set(paired) | release_images)
        inputs = sorted((key, *window_inputs[key]) for key in window_inputs.keys() & eligible & builders.keys())
        if inputs:
            signature = (signature, "window-inputs50", inputs)
            for key, helper, values in inputs:
                args = ",".join(name+"="+value for name,value in values)
                report.append(f"WindowInputs50\tDialog\t{key}\t{helper}\t{args}")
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
    if grids:
        from .compiler.startup_grids import bind as bind_startup_grids
        signature = bind_startup_grids(graph, source, grids, scripts.include_names, report, lines, signature, handoffs)
    graph.stock_slots=slot_plans
    if handoffs:
        graph.player_heads.update(handoffs.histories)
    from .compiler.ui_emission import UIEmission
    ui = UIEmission(graph, rows, report, lines, checks)
    signature = ui.prepare_windows(shared_recipes, signature)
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
                                 and len(rules)==1 and not rules[0][0] and rules[0][1]=="c_triggerControlTypePanel"}, cursor_tree=cursor_tree)
        if graph.fixed_meters:
            # The same declaration can select another cell in a later map
            # revision. Reject the old layout before touching live controls.
            signature = (signature, "fixed-meters50", sorted(graph.fixed_meters.items()))
        if graph.layout_groups:
            signature = (signature, "layout-groups50", tuple(graph.layout_groups.items()))
    if expanded and observed:
        from .compiler.registered_ui import bind_windows
        signature = bind_windows(graph, scripts, rows, scalar, rebuild, observed, lines, signature)
    if observed and factory_positions:
        from .analysis.registered_effects import registered_profiles
        from .verification.graph_controls import covered_operations
        graph.registered = registered_profiles(rows, scripts, scalar, rebuild, factory_positions, covered_operations, fixed_triggers, report, loop_children=loop_children, samples=graph.registered_samples)
    if expanded:
        ui.certify_controls(source, scripts, fixed_triggers, children, builders, raw,
                            displaced, retained, cursor_tree, profiles)
        signature = ui.bind_art(signature, art_windows, private, builders, eligible, handoffs, closed_windows)
        signature = ui.bind_layout(
            signature, source, scripts, fixed_triggers, children, builders, private, specialized,
            live_links, stock_checks, closed_windows, selector_windows, clock_keys, position_panels,
            positioned, displaced,
        )
    if shared and graph.built:
        from .compiler import attached_buttons
        from .frontend.recovery_ast import index as attached_index
        attached_buttons.bind(attached_index(source), shared, shared_recipes, graph, builders,
                              startup_callbacks, scripts.include_names, report, lines, rows)
        if shared_recipes.attached:
            signature=(signature,"attached-buttons50",[(path, owner, shared_recipes[path])
                       for path,owner in shared_recipes.attached.items()])
    signature = ui.emit_controls(signature, shared, shared_recipes, parts, positioned,
                                 displaced, live_links)
    from .compiler.selections import compile_selections
    pages = {}
    if expanded and graph.windows:
        from .compiler.selections import dialog_pages
        reserved = set(sparse) | set(derived) | absent | set(scripts.static_refs) | set(scripts.literal_handles)
        pages = dialog_pages(source, rows, graph.windows, scripts.include_names, report, reserved)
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
        signature = ui.bind_images(
            signature, source, scripts, fixed_triggers, builders, eligible, specialized,
            live_links, positioned, conflicts, startup_callbacks, private, children,
        )
        signature = ui.bind_surfaces(
            signature, source, scripts, fixed_triggers, builders, private, live_links, children,
            raw, startup_callbacks, stock_checks, handoffs, conditional, retained, set(paired) | set(seat_pairs),
        )
    from .compiler import transfer_plan as emit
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
    if paired:
        image_pairs.surfaces(lines)
        from .compiler import pair_history
        history = pair_history.bind(paired,rows,handoffs,graph,builders,report,lines,checks)
        if history:
            signature=(signature,"pair-history50",history)
    if surface_plans:
        panel_surfaces.runtime(lines)
    if member_goals:
        lines.append(galaxy("ObjectiveMember50"))
        signature = (signature, "owned-objective-members50", sorted(member_goals.items()))
    schema = hashlib.sha256(repr(signature).encode()).hexdigest()[:16]
    from .compiler.adapter import render
    return render(lines,
        emit.FieldLayout(
            rows=rows, expanded=expanded, revision=revision, schema=schema,
            index_controls=index_controls, color_runs=color_runs, sparse=sparse,
            sparse_defaults=sparse_defaults, absent=absent, derived=derived, conflicts=conflicts,
            labels=labels, user_rows=user_rows, scripts=scripts, source=source, cursor_tree=cursor_tree,
        ),
        emit.UiBindings(
            shared_recipes=shared_recipes, aliases=selections, isolated_io=isolated_io, hosts=hosts,
            startup_arrays=startup_arrays, sites=sites, copies=copies,
            seat_children=seat_children, shared=shared, image_recipes=image_recipes, grids=grids,
            isolated=isolated, observed=observed, dormant=dormant, empty_controls=empty_controls, click_ids=click_ids,
            widget_slots=widget_slots, unbound_cells=unbound_cells, rebuild=rebuild, scalar=scalar, loop_children=loop_children,
            factory_positions=factory_positions, reset_labels=reset_labels, children=children,
            staged=(staged if expanded else {}), frames=frames, external_layouts=external_layouts, surface_plans=surface_plans, passive=passive, transparent=transparent, seat_pairs=seat_pairs,
            paired=paired, builders=builders, private=private,
            reset_parents=(reset_parents if expanded else {}), positioned=positioned,
            position_panels=position_panels,
            live_links=live_links, raw_controls=raw, graph=graph, decorations=profiles, displaced=displaced,
        ),
        emit.WorldBindings(
            motion=motion, visuals=visuals, visual_paths=visual_paths,
            table_visuals=table_visuals, track_boards=track_boards, cinema=cinema, ai=ai,
            geometries=geometries, bindings=bindings, placed_fields=placed_fields,
            startup_fields=startup_fields, region_args=region_args, private_timers=timer_ui.timers,
            retire_timers=timer_ui.retired, direct_windows=timer_ui.direct, windows=timer_ui.recipes, owned_windows=timer_ui.owned, window_clocks=timer_ui.clocks,
            checked_windows=timer_ui.checked, startup_timers=startup_timers, boards=boards,
            checked_boards=checked_boards, goals=goals, destroyed_all=destroyed_all, member_goals=member_goals,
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
        lifecycle=lifecycle, fade_rows=fade_rows, private_images=private_images,
    )
