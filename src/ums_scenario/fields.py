"""Generate typed checkpoint readers, writers and UI bindings."""

import hashlib
import re

from .analysis.ownership import ownership
from .analysis.globals import ScriptState
from .analysis.field_names import library_credential, named_variables
from .compiler import image_pairs, startup_slots, local_panels, player_images
from .compiler.dialogs import project_families as dialog_families, dialog_templates, dialog_projection
from .compiler.window_templates import guarded_constructor, window_templates
from .films import CINEMA
from .presentation import binding_key
from .source import (
    LIVE,
    PARTIAL,
    PATH,
    TYPES,
    UI,
    arguments,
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
        for name,rows in tree["stockRecipes"]:
            if name in tree["positionedLayouts"] and all(r[1]=="c_triggerControlTypePanel" for r in rows):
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
    windows = window_templates(source) if expanded else {}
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
    seat_candidates=[]
    builders, children, private = dialog_families(source, flag_controls, flag_panels, staged_images, scripts.include_names, presets, slot_arrays, scripts.local_panels, copies, seat_candidates) if expanded else ({}, {}, {})
    paired = image_pairs.extend_builders(source, builders) if expanded else {}
    hints = discover(code)
    boards = {
        shape(field) for field in re.findall(
            r"\b(" + PATH + r")\s*=\s*(?:BoardLastCreated|BoardCreate)\s*\(", code
        )
    } if expanded else set()
    track_boards = expanded and bool(boards or re.search(r"\bBoardCreate\s*\(", code))
    from .frontend.recovery_ast import private_boards
    checked_boards = (private_boards(source) & boards) - scripts.include_names if track_boards else set()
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
    rows = []
    absent = set()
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
    startup_fields=dict(scripts.startup_regions)
    checks=[]
    dormant={}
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
    range_points, player_events, region_events = {}, {}, {}
    persistent = permanent_triggers(source,clock_keys,scripts.region_ids,scripts.point_ids,scripts.region_names,
                                    variable_units=True,timer_fields=timer_fields,placed_listeners=scripts.placed_listeners,
                                    startup_timers=startup_timers, unit_ids=scripts.unit_ids, range_points=range_points, player_events=player_events,
                                    region_events=region_events) if expanded else {}
    if expanded:
        startup_timers.update(scripts.external_clocks & timer_fields)
        persistent.update(scripts.external_triggers)
        persistent.update({k:(v[1],[]) for k,v in scripts.circle_events.items()})
        for plan in scripts.library_loops.values():
            if plan.owner:
                for name in set(plan.clocks) & timer_fields:
                    startup_timers.add(name)
                    report.append(f"LibraryClockRead\ttimer\t{name}\tUMSW_Run{plan.owner}")
    startup_timers.difference_update(scripts.include_names)
    fixed_triggers = {}
    immediate = {}
    pending_units = {}
    tick_triggers = set()
    managed_triggers={}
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
        evidence = managed_fields.get(shape(path))
        if evidence and evidence[0] == t:
            report.append(f"{evidence[1]}\t{t}\t{path}\t{evidence[2]}")
            continue
        if expanded and shape(path) in owners and t in ("Ping", "actor", "revealer"):
            reason=owners[shape(path)]
            status="Supported" if t=="Ping" and reason.startswith("Checked permanent marker ") else "Partial"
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
            report.append(describe_binding(path, callback, events, scripts, clock_keys, tick_triggers))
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
                and shape(path) not in scripts.scalar_widgets
                and path not in stock and path not in image_recipes
                and not (t == "Control" and loops and re.match(r"lib\w+_gv_", path))):
            report.append(f"Partial\t{t}\t{path}\tAST isolated UI lifetime, live properties only")
            rows.append((path,t,loops))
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
            report.append(f"Partial\tControl\t{path}\tPlacement, size, flags, live inputs and recorded properties on live library controls")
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
            if not loops and path in startup_fields:
                placed_fields.add(path)
                status="Partial" if path in scripts.mutable_geometry else "Supported"
                note=" Additive geometry may change." if path in scripts.mutable_geometry else ""
                report.append(f"{status}\tregion\t{path}\tStartup identity, host and offset.{note}")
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
        if t == "Dialog" and path in builders:
            reason = "UI-only builder and live controls"
        report.append(f"{mode}\t{t}\t{path}\t{reason}")
        rows.append((path, t, loops))
    if manual:
        raise ValueError("Unknown integer handle: " + next(iter(manual)))

    def slots(loops):
        count = 1
        for _, size in loops:
            count *= int(size)
        return count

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
    rebuild = {}
    owners = {shape(path): (path,dims) for path,t,dims in rows if path in observed and t=="Dialog"}
    for path,t,dims in rows:
        if path not in observed or shape(path) not in scripts.widget_recipes:
            continue
        parent,args = scripts.widget_recipes[shape(path)]
        if parent and (parent not in owners or owners[parent][1]!=dims):
            continue
        rebuild[path]=(owners[parent][0] if parent else "",args)
        report.append(f"WidgetFactory\t{t}\t{path}\tAST creation and generation-checked retirement of owned slots.")
    scalar = {}
    unbound_cells = {}
    fade_rows = list(rows)
    if expanded and scripts.scalar_widgets:
        from .compiler.dialogs import observed_families, expand_fixed_controls
        scalar = observed_families(scripts.scalar_widgets, observed, report)
        rows,unbound_cells = expand_fixed_controls(rows, observed, scalar)
        if scalar:
            signature=(signature,"registered-scalar47",sorted(scalar.items()))
    from .compiler.dialogs import inherited_labels
    reset_labels = inherited_labels(scripts, scalar, checks, report)
    if reset_labels:
        signature=(signature, "inherited-label47", sorted(reset_labels.items()))
    if rebuild:
        signature=(signature,"widget-slot47",sorted(rebuild.items()))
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
    if expanded and scripts.startup_regions:
        signature=(signature,"startup-regions47",scripts.startup_regions)
    if placed_fields:
        signature=(signature,"placed-fields47",sorted(placed_fields))
    motion = scripts.motion_ids if expanded else ()
    if motion:
        signature=(signature,"placed-motion47",motion)
    if expanded and transformed and "void UMSR47_SaveTableSight()" in transformed:
        signature=(signature,"vision-table47")
        report.append("VisionTable\trevealer\tDataTableSetRevealer")
    from .compiler import user_fields
    user_rows, notices = user_fields.selectors(source,data_folder) if expanded else ([], [])
    report.extend(notices)
    if user_rows:
        signature=(signature,"user-data47",user_rows)
        checks.extend(user_fields.calls(user_rows,1))
    if checked_boards:
        signature=(signature,"private-board47",tuple(sorted(checked_boards)))
    if checked_windows:
        signature=(signature,"private-window47",tuple(sorted(checked_windows.items())))
    # Two layouts can have identical field types and dimensions but route
    # a saved slot to different controls. Validate the paths before replay.
    routes = sorted((path, sorted(frames[path])) for path, kind, _ in rows
                    if kind == "Control" and path in frames)
    if routes:
        signature = (signature, "stock-routes47", routes)
        sizes = {path: len(bindings) for path, bindings in routes}
        for i, entry in enumerate(report):
            parts = entry.split("\t", 3)
            if (len(parts) == 4 and parts[:2] == ["Partial", "Control"]
                    and parts[2] in sizes and parts[3] == "Existing control"):
                report[i] = ("\t".join(parts[:3]) + f"\tStock layout with {sizes[parts[2]]} binding rules. "
                             "Internal template properties are not verified.")
    from .compiler import shared_ui
    shared = shared_ui.bindings(source, rows, scripts, set(grids) | set(observed) | set(isolated)
                                | set(aliases) | set(frames) | set(rebuild), report) if expanded else {}
    shared_recipes = shared_ui.factories(source, shared, rows, report,
                       set(scripts.include_names) | set(scalar) | set(isolated) | set(aliases) | set(rebuild)
                       | set(grids) | set(observed) | set(frames) | set(private) | set(staged_images) | set(image_recipes))
    if shared:
        signature = (signature, "shared-ui47", sorted(shared.items()), list(shared_recipes.items()))
        checks.extend(shared_ui.transfer(path, t, loops, "Check", False, shared_recipes)
                      for path, t, loops in rows if path in shared)
    paired = image_pairs.bind(paired, rows, set(observed) | set(shared) | set(private) | set(children) |
                              set(image_recipes) | set(frames) | set(isolated) | set(grids) | set(aliases),
                              scripts.include_names, report, checks)
    if paired:
        signature=(signature,"exclusive-image47",sorted(paired.items()))
    sites = []
    if presets:
        from .compiler.dialogs import bind_presets, order_presets
        blocked = set(grids) | set(observed) | set(isolated) | set(aliases) | set(frames) | set(rebuild)
        sites = bind_presets(rows, presets, builders, children, blocked | set(shared) | set(image_recipes), report)
        if sites:
            signature = (signature, "window-presets47", sites)
    stock_checks=[]
    position_links=[]
    positioned.intersection_update(path for path,kind,_ in rows if kind=="Control")
    if positioned:
        signature=(signature,"stock-live-layout47",tuple(sorted(positioned)))
        report.extend("StockPosition\tControl\t"+path for path in sorted(positioned))
    factory_positions = {key for registry in (rebuild, scalar) for key,(parent,_) in registry.items() if parent}
    if factory_positions:
        signature=(signature,"owned-layout47",tuple(sorted(factory_positions)))
        report.extend("OwnedPosition\tControl\t"+key for key in sorted(factory_positions))
        positioned.update(factory_positions)
    moving_children = {key for key, row in staged_images.items() if row[6]}
    if moving_children:
        signature=(signature,"staged-placement47",tuple(sorted(moving_children)))
    if scripts.circle_events:
        signature=(signature,"event-circles47",sorted(scripts.circle_events.items()))
    if region_events:
        signature=(signature,"registered-regions47",sorted(region_events.items()))
    if player_events:
        signature=(signature,"registered-players47",sorted(player_events.items()))
    lines = [galaxy("LibraryLayout")] if grids else []
    hosts=local_panels.certify(scripts,rows,persistent,fixed_triggers,report,checks,lines,slot_arrays)
    startup_arrays = startup_slots.certify(slot_arrays,rows,persistent,fixed_triggers,scripts.include_names,report,checks,lines)
    if hosts:
        signature=(signature,"local-panels47",hosts)
    if startup_arrays:
        signature=(signature,"startup-arrays47",startup_arrays)
    lines.extend(body for body, _, _ in shared_recipes.values())
    if checked_boards:
        lines.append(galaxy("PrivateBoard"))
    if checked_windows:
        lines.append(galaxy("PrivateWindow"))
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
    if geometries:
        lines.append(galaxy("WaitShapes").replace("UMSW_","UMSF47_").replace("wait geometry","field geometry"))
        lines.append(galaxy("PrivateRegion"))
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
        # A proven constructor says nothing about private template state.
        # Keep the partial rating, but describe the actual recovery contract.
        for i, entry in enumerate(report):
            parts = entry.split("\t", 3)
            if len(parts) != 4 or parts[0] != "Partial":
                continue
            _, kind, path, reason = parts
            if path in shared_recipes:
                report[i] = f"Partial\t{kind}\t{path}\tShared constructor and seat state. Unobserved template properties excluded."
                continue
            if kind == "Control" and path in children and reason == "Existing control":
                if path in staged:
                    kind_name=staged[path][0].removeprefix("staged_")
                    detail = ("Caption presence and style checked against the journal." if kind_name=="label"
                              else "Artwork uses the setter journal." if kind_name=="image" else "Static constructor arguments.")
                    report[i]=(f"Supported\tControl\t{path}\tStaged private startup {kind_name} under {children[path][0]}. "
                               f"Parent, dimensions and fade checked. {detail}")
                    continue
                if path in verified_controls and verified_controls[path][0]=="label":
                    writes = verified_controls[path][1]
                    report[i] = (f"Supported\tControl\t{path}\tPrivate startup label under {children[path][0]}. "
                                 f"Localized caption captured for active seats, {writes} text writes. No writeout.")
                    continue
                if path in verified_controls:
                    report[i] = (f"Supported\tControl\t{path}\tPrivate startup button under {children[path][0]}. "
                                 "Immutable constructor, parent and per-player enabled and visible flags checked.")
                    continue
                report[i] = (f"Partial\tControl\t{path}\tRecreate under {children[path][0]}, verify parent. "
                             "Standard enabled and visible flags checked per player. Unobserved template properties excluded.")
            elif kind == "Dialog" and path in private and flag_panels.get(path) and verified_controls.keys() >= set(flag_panels[path]):
                report[i] = (f"Supported\tDialog\t{path}\tPrivate startup window with {len(flag_panels[path])} controls. "
                             "Stable constructor, visibility, background and complete child ownership.")
            elif kind == "Dialog" and path in eligible and path in builders and reason == "Existing window":
                report[i] = (f"Partial\tDialog\t{path}\tWindow constructor available. "
                             "Only observed properties and tracked children can be replayed.")
        from .compiler.dialogs import emit_constructors
        emit_constructors(lines,report,children,builders,eligible,paired)
        from .compiler.dialogs import label_resets
        reset_parents = label_resets(lines, staged, flag_panels)
    seat_pairs={}
    if seat_candidates and transformed:
        blocked=set(observed)|set(shared)|set(isolated)|set(frames)|set(grids)|set(aliases)|set(paired)|set(builders)|set(image_recipes)
        seat_pairs=player_images.certify(seat_candidates,scripts,rows,persistent,fixed_triggers,blocked,checks,report,lines)
        if seat_pairs:
            signature=(signature,"player-images48",sorted(seat_pairs.items()))
            if not staged: lines.append(galaxy("CheckStartupImage"))
            if not (children or image_recipes or rebuild or scalar or paired): lines.append(galaxy("ForgetControl"))
    seat_children={value[0] for value in seat_pairs.values()}
    if copies:
        signature=control_copies.certify(copies,staged,signature,report,checks)
    schema = hashlib.sha256(repr(signature).encode()).hexdigest()[:16]
    from .compiler.dialogs import field_names
    conflicts, labels = field_names(scripts, code)
    for action in (
        ["Refresh", "Save", "Restore", "Prepare"]
        if expanded
        else ["Refresh", "Save", "Restore"]
    ):
        first_line = len(lines)
        save = action == "Save"
        lines += [
            "// "
            + {
                "Refresh": "Refresh handles created by late map events.",
                "Save": "Write supported map globals.",
                "Restore": "Apply values after world objects exist.",
                "Prepare": "Bind new live handles before applying the snapshot.",
            }[action],
            "void UMS_Auto" + action + "() {",
            "    string k;",
            "    int p;",
            "    int mask;",
            *(["    int umsSharedNew47=0;"] if shared_recipes and action=="Prepare" else []),
            *(["    color umsPreviousColor47;"] if color_runs and action in ("Save", "Restore") else []),
            *(["    int scanCost=0;"] if sparse and action in ("Save", "Restore") else []),
            *([f"    int slot{i};" for i in range(max(len(d) for _,d in aliases.values()))] if aliases else []),
        ]
        lines += [
            f"    int i{i};"
            for i in range(max((len(a) for _, _, a in rows), default=0))
        ]
        if isolated_io and action in ("Save","Prepare"):
            lines.append("    UMSL47_LinkBegin();")
        lines.extend(local_panels.bind(action,hosts))
        link_start=len(lines)
        if action=="Refresh" and index_controls:
            lines.append("    UMSW_ResetButtons();")
        if action=="Restore" and any(t=="soundlink" for _,t,_ in rows):
            lines.append("    soundlink umsEmptySound;")
        if action == "Save":
            if startup_arrays:
                lines.append('    if (!UMSF47_StartupSlots(true)) { return; }')
            if revision:
                if not re.fullmatch(r"[a-f0-9]{24}",revision):
                    raise ValueError("Invalid game revision")
                lines.append(f'    UMS_SaveString("MapRevision42","{revision}");')
            lines.append(f'    UMS_SaveString("Bindings19","{schema}");')
        if action == "Restore":
            lines.append(
                f'    if (UMS_LoadString("Bindings19")!="{schema}") {{ DataTableSetString(true,"UMS.FieldReport","Bindings missing or changed. Map variables untouched."); return; }}'
            )
        if action in ("Save","Restore"):
            lines.extend(dispatch.call(table,0 if save else 2) for table in tables)
        if motion and action in ("Save","Restore"):
            phase=0 if save else 2
            reason="UMS.Block" if save else "UMS.VerifyError"
            lines.append(f'    if (!UMSF47_RegionMotion({phase})) {{ DataTableSetString(true,"{reason}","Invalid placed region state"); return; }}')
        if visuals and action in ("Save","Restore"):
            lines.append("    UMSV47_Begin("+str(save).lower()+");")
            if table_visuals:
                lines.append("    UMSV47_TableIO("+str(save).lower()+");")
        if track_boards and action in ("Save", "Restore"):
            lines.append("    UMSX_BoardIO(" + str(save).lower() + ");")
        if cinema and action in ("Save", "Restore"):
            lines.append("    UMS_Film" + action + "();")
        if ai and action in ("Save", "Restore"):
            lines.append("    UMSA_Waves(" + str(save).lower() + ");")
            lines.append("    UMSA_Options(" + str(save).lower() + ");")
        ordered = (
            sorted(rows, key=lambda field: {"timer": 0, "TimerWindow": 2, "Control": 3}.get(field[1], 1))
            if action == "Prepare"
            else rows
        )
        if aliases:
            ordered=sorted(ordered,key=lambda row: row[0] in aliases)
        if derived:
            ordered=sorted(ordered,key=lambda row: row[0] in derived)
        if shared_recipes and action == "Prepare":
            order = {path:i for i,path in enumerate(shared_recipes)}
            ordered = sorted(ordered, key=lambda row: order.get(row[0],len(order)))
        if sites and action == "Prepare":
            ordered = order_presets(ordered, sites)
        for path, t, loops in ordered:
            if path in copies or (action=="Prepare" and path in seat_children): continue
            if path in shared:
                lines.append(shared_ui.transfer(path, t, loops, action, index_controls, shared_recipes))
                continue
            if (path in derived or path in scripts.static_refs or path in scripts.literal_handles) and action not in ("Save","Restore"):
                continue
            if path in image_recipes and action not in ("Save","Prepare"):
                continue
            grid_index = path in grids and index_controls and action == "Refresh"
            if not grid_index and (path in grids or path in isolated or path in observed or shape(path) in scripts.external_widgets) and action not in ("Save","Prepare"):
                continue
            if action == "Prepare" and t not in (
                "timer",
                "TimerWindow",
                "Dialog",
                "Control",
            ):
                continue
            if action == "Refresh":
                if t not in UI | {"trigger"}:
                    continue
            elif expanded and (
                t == "Dialog"
                and action in ("Save", "Prepare")
                or t == "Control"
                and action in ("Save", "Prepare")
            ):
                pass
            elif (
                path not in fixed_triggers and path not in managed_triggers and path not in derived and path not in scripts.static_refs and path not in scripts.literal_handles
                and t not in TYPES
                and not (expanded and t=="sound")
                and not (visuals and t=="actor" and shape(path) in visual_paths)
                and path not in geometries and t not in bindings
                and path not in absent
                and t not in LIVE
                and t not in {"Objective", "playergroup", "timer", "text", "bitmask"}
                and not (cinema and t == "Cutscene")
            ):
                continue
            key = "A" + hashlib.sha256((path + t).encode()).hexdigest()[:16]
            pad = "    "
            compact = path in sparse and action in ("Save", "Restore")
            if compact:
                lines += ["    p=0;", "    mask=0;"]
            for i, size in loops:
                lines += [pad + i + "=0;", pad + f"while ({i}<{size}) {{"]
                pad += "    "
            root_name = re.match(r"\w+",path)[0]
            v = ("@global@" if root_name in conflicts else "") + path
            lines.append(
                pad
                + 'k="'
                + key
                + '"'
                + "".join('+"_"+IntToString(' + i + ")" for i, _ in loops)
                + ";"
            )
            if save and path in dormant:
                sentinel = "c_invalidDialogId" if dormant[path]=="Dialog" else "c_invalidDialogControlId"
                key_line = lines[-1]
                lines.append(pad + f'if ({v}!={sentinel}) {{ DataTableSetString(true,"UMS.Block","Unexpected library widget {path}"); return; }}')
                checks.extend([key_line,f'        if (UMS_LoadInt(k)!={sentinel} || {v}!={sentinel}) {{ DataTableSetString(true,"UMS.Block","Unexpected library widget {path}"); return false; }}'])
            if save and (t in bindings or path in geometries) and path not in scripts.static_refs:
                for i,size in loops:
                    checks.append(f"        {i}=0; while ({i}<{size}) {{")
                args = f"k,{v}" if t == "bank" else "k"
                valid=f"UMS47_{t}Valid({args})"
                if path in placed_fields:
                    valid="(UMS_LoadInt(k)>0 && UMS47_regionValid(k))"
                    if path in startup_fields:
                        valid=f"({v}!=null && UMS_LoadInt(k)==UMSF47_RegionKey({v}) && UMS47_regionValid(k))"
                if path in geometries:
                    suffix="AttachedShape" if geometries[path].endswith("Attached") else "Shape"
                    valid=f"UMSF47_Valid{suffix}(k,{str(geometries[path].startswith('RegionCircle')).lower()})"
                checks.extend([lines[-1],f'        if (!{valid}) {{ DataTableSetString(true,"UMS.Block","Invalid {t} reference "+k); return false; }}'])
                for i,size in reversed(loops):
                    checks.append(f"        {i}+=1; }}")
            if path in derived:
                if save:
                    checks.extend([lines[-1],galaxy("LiteralHandleCheck").rstrip()])
                owner=derived[path]
                factory="ActorScopeFromUnit" if t=="actorscope" else "UMS47_ResolveWave"
                stmt=galaxy("UnitHandleSave" if save else "UnitHandleLoad").strip()
                if t=="wave" and not save:
                    stmt=stmt.replace("@factory(@owner)", "@factory(@owner,k)")
                stmt=stmt.replace("@capture",galaxy("WaveCapture") if t=="wave" else "")
                stmt=stmt.replace("@verify",galaxy("WaveVerify") if t=="wave" else "")
                stmt=stmt.replace("@field",v).replace("@factory",factory)
                stmt=stmt.replace("@owner",("@global@" if owner in conflicts else "")+owner)
            elif path in scripts.literal_handles:
                if save:
                    stmt = galaxy("LiteralHandleSave").strip().replace("@field",v)
                    checks.extend([lines[-1],galaxy("LiteralHandleCheck").rstrip()])
                else:
                    stmt = galaxy("LiteralHandleLoad").strip().replace("@field",v).replace("@factory",scripts.literal_handles[path])
            elif path in scripts.static_refs:
                from .compiler.static_refs import checkpoint_ref
                stmt=checkpoint_ref(t,v,scripts.static_refs[path],save,checks,lines[-1])
            elif path in click_ids:
                if action == "Save":
                    stmt = f"UMS_SaveInt(k,{v});"
                elif action == "Prepare":
                    stmt = f"if (libA55E0401_gv_ums_sameSession) {{ {v}=UMS_LoadInt(k); }} else {{ {v}=c_invalidDialogControlId; }}"
                else:
                    stmt = ""
            elif path in aliases:
                target,dims=aliases[path]
                if target.split("[",1)[0] in conflicts:
                    target="@global@"+target
                for j,(index,_) in enumerate(dims):
                    target=target.replace("["+index+"]",f"[slot{j}]")
                if action=="Save":
                    stmt="p=0; mask=0; "
                    for j,(_,size) in enumerate(dims):
                        stmt+=f"slot{j}=0; while (slot{j}<{size}) {{ "
                    stmt+=f"p+=1; if ({v}>0 && {target}=={v}) {{ mask=p; }} "
                    for j in reversed(range(len(dims))):
                        stmt+=f"slot{j}+=1; }} "
                    # Zero is missing, one is deliberately clear, others
                    # name a one-based slot plus one in the restored array.
                    stmt+=f'if ({v}>0 && mask==0) {{ DataTableSetString(true,"UMS.Block","Missing selection owner "+k); return; }} '
                    stmt+='UMS_SaveInt(k+"Alias",mask+1);'
                    for i,size in loops:
                        checks.append(f"        {i}=0; while ({i}<{size}) {{")
                    checks.extend([lines[-1],f'        if (UMS_LoadInt(k+"Alias")<1 || UMS_LoadInt(k+"Alias")>{slots(dims)+1}) {{ DataTableSetString(true,"UMS.Block","Invalid selection slot "+k); return false; }}'])
                    for i,size in reversed(loops):
                        checks.append(f"        {i}+=1; }}")
                elif action=="Prepare":
                    stmt=f'p=UMS_LoadInt(k+"Alias")-1; {v}=c_invalidDialogControlId; if (p>0 && p<={slots(dims)}) {{ p-=1; '
                    for j,(_,size) in reversed(list(enumerate(dims))):
                        stmt+=f"slot{j}=p%{size}; p=p/{size}; "
                    stmt+=f'{v}={target}; if ({v}<=0) {{ DataTableSetString(true,"UMS.VerifyError","Selection control missing "+k); }} }}'
                else:
                    stmt=""
            elif shape(path) in scripts.external_widgets:
                stmt=f'UMSL47_ExternalWidget(k,{v},{str(t=="Control").lower()},{str(save).lower()});'
            elif path in observed:
                stmt=f"UMSL47_Widget(k,{v},{str(t=='Control').lower()},{str(save).lower()});"
                if path in unbound_cells:
                    stmt=f"if ({unbound_cells[path]}) {{ {stmt} }}"
                if path in rebuild or path in scalar:
                    control=str(t=="Control").lower()
                    release=f"UMSL47_DialogDestroy({v});"
                    parent,args = scalar[path] if path in scalar else rebuild[path]
                    if save:
                        from .compiler.dialogs import widget_check
                        widget_check(checks, path, parent, loops, lines[-1])
                        report.append(f"WidgetPreflight\t{t}\t{path}\t{parent or '-'}")
                    params = "" if path in scalar else ",".join(args)
                    live = f"UMSL47_DialogLive({v})"
                    verified = live
                    create = f"{v}=DialogCreate({params}); if ({v}>0) {{ {v}=UMSL47_Claim(k,false,UMSL47_DialogLastCreated()); }}"
                    if parent:
                        if parent.split("[")[0].split(".")[0] in conflicts:
                            parent="@global@"+parent
                        live=f"UMSL47_ImageLive({v})"
                        verified=f"UMSL47_ChildLive({v},{parent})"
                        create=(f"if (UMSL47_DialogLive({parent})) {{ "
                                f"{v}=libNtve_gf_CreateDialogItemImage({parent},{params}); "
                                f"if ({v}>0) {{ {v}=UMSL47_Claim(k,true,UMSL47_DialogControlLastCreated()); }} }}")
                        release=f"UMSL47_ForgetControl({v}); UMSL47_DialogControlDestroy({v});"
                    if path in scalar:
                        create = f"UMSX_Scalar{key}();"
                        if parent:
                            owner_key = binding_key(scalar[path][0], "Dialog")
                            guard = f'UMSL47_Owns("{owner_key}",false,{parent}) && UMSL47_DialogLive({parent})'
                            verified = f"({guard} && {verified})"
                            create = f"if ({guard}) {{ {create} }}"
                    if save and path in factory_positions:
                        # Both accesses need current ownership. A parent can be retired
                        # during another family’s restore before the layout pass drains.
                        position_links.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                        ref_key=lines[-1].strip().removeprefix("k=").removesuffix(";")
                        position_links.append(f"    if (UMSL47_Owns({ref_key},true,{v}) && {verified}) {{ UMSX_Key({ref_key},0,{v}); }} else {{ UMSX_Key({ref_key},0,0); }}")
                        position_links.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                        stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                        stock_checks.extend([lines[-1], f'    if (UMS_LoadInt(k+"Slot47")==2 && UMSL47_Owns(k,true,{v}) && {verified}) {{ UMSX_CheckStock47(k,{v}); }}'])
                        stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                        stmt=f"UMSX_StockPosition47({v}); " + stmt
                    recipe = galaxy("CaptureWidget" if save else "RebuildWidget")
                    if not save and path in reset_labels:
                        recipe = galaxy("LabelReset") + recipe
                        stmt += f" UMSL47_LabelApplied(k,{v});"
                    stmt=(recipe
                          .replace("@live",live).replace("@verified",verified)
                          .replace("@field",v).replace("@control",control).replace("@release",release)
                          .replace("@restore",stmt).replace("@capture",stmt).replace("@create",create))
            elif path in isolated:
                stmt=f"UMSL_Widget(k,{v},{isolated[path]},{str(t=='Control').lower()},{str(save).lower()});"
            elif grid_index:
                stmt = f"if ({v}>0) {{ UMSW_Track(k,{v}); }}"
            elif path in grids:
                stmt=f"if ({v}>0) {{ UMSL_Grid(k,{v},{str(save).lower()}); }}"
            elif expanded and action == "Prepare":
                if t == "Control":
                    stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},false); }}"
                    if path in children:
                        parent = children[path][0]
                        if parent in conflicts:
                            parent = "@global@" + parent
                        child_factory = "UMSX_Child" + binding_key(path, "Control")
                        verify_image=""
                        if path in staged:
                            suffix=staged[path][0].removeprefix("staged_").capitalize()
                            verify_image=f" UMSX_CheckStartup{suffix}47(k,{v});"
                        # 0 = older snapshot without a presence record. Do not
                        # interpret a missing field as an instruction to destroy.
                        stmt = (" ".join(line.strip() for line in galaxy("ChildPrepare").splitlines())
                                .replace("@child",v).replace("@parent",parent).replace("@factory",child_factory)
                                .replace("@restore",stmt).replace("@verify",verify_image))
                    if path in image_recipes:
                        parent, create = image_recipes[path]
                        stmt = (
                            f'if (UMS_LoadBool(k+"Live")) {{ if ({v}<=0 && {parent}>0) {{ {v}={create}; }} {stmt} }} '
                            f'else if ({v}>0) {{ UMSL47_ForgetControl({v}); DialogControlDestroy({v}); {v}=c_invalidDialogControlId; }}'
                        )
                    if path in frames:
                        choices = []
                        for indices, kind, layout in frames[path]:
                            condition = " && ".join(f"i{j}=={value}" for j, value in enumerate(indices) if value!="*")
                            # An ID may be positive again but now identify a different
                            # stock frame. A missing path is also an unverified handle.
                            recorded = f'"UMS.xml."+IntToString({v})'
                            hookup = (
                                f'if ({v}<=0 || !DataTableValueExists(true,{recorded}) || '
                                f'DataTableGetString(true,{recorded})!={layout}) {{ '
                                f'{v}=UMSX_DialogControlHookupStandard({kind},{layout}); }}'
                            )
                            choices.append(f"if ({condition}) {{ {hookup} }}" if condition else hookup)
                            report.append(f"LayoutBinding\t{kind}\t{path}\t{condition} {layout}")
                        stmt = (
                            f'if (UMS_LoadBool(k+"Live")) {{ {" ".join(choices)} '
                            f'if ({v}<=0) {{ DataTableSetString(true,"UMS.VerifyError","Layout binding missing "+k); }} '
                            f'else {{ {stmt} }} }} '
                            f'else {{ {v}=c_invalidDialogControlId; }}'
                        )
                elif t == "timer":
                    stmt = f"UMSX_Timer(k,{v},false);"
                    if path in private_timers:
                        stmt = f"if ({v}==null && UMS_LoadInt(k)==1) {{ {v}=TimerCreate(); }} " + stmt
                    if path in retire_timers:
                        stmt = (f"if (UMS_LoadInt(k)==-1 && {v}!=null) {{ UMSX_RetirePrivateTimer({v}); {v}=null; }} "
                                "else " + stmt)
                elif t == "TimerWindow" and path in direct_windows:
                    owner = direct_windows[path][0]
                    params = ",".join(direct_windows[path])
                    stmt = (f'if (UMS_LoadBool(k+"Live")) {{ '
                            f'if ({v}<=0 && {owner}!=null) {{ {v}=TimerWindowCreate({params}); }} '
                            f'else if ({v}>0 && {owner}!=null) {{ TimerWindowSetTimer({v},{owner}); }} '
                            f'}} else if ({v}>0) {{ TimerWindowDestroy({v}); {v}=0; }}')
                elif t=="Dialog" and path in seat_pairs:
                    stmt = player_images.emit(seat_pairs,path,False)
                elif t == "Dialog" and path in paired:
                    stmt = image_pairs.emit(path,paired[path],v,conflicts,False)
                elif t == "Dialog" and path in builders:
                    index = "i0" if "[i0]" in path else ""
                    stmt = f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ UMSX_UI{key}({index}); }}'
                    if path in private:
                        stmt += f' else if (!UMS_LoadBool(k+"Live") && UMS_LoadInt(k+"Life")==1 && {v}>0) {{ UMSX_Retire{key}(); }}'
                    if path in reset_parents:
                        stmt += f' if (UMS_LoadBool(k+"Live") && {v}>0) {{ UMSX_ResetSuffix{key}(); }}'
                elif t == "TimerWindow" and windows.get(shape(path)):
                    stmt = (f'if (UMS_LoadBool(k+"Live") && {v}>0 && UMS_LoadInt(k+"WindowBorder")==0 '
                            f'&& UMSX_WindowBorder({v})!=0) {{ TimerWindowDestroy({v}); {v}=0; }} '
                            f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {guarded_constructor(windows[shape(path)],v)} }}')
                else:
                    stmt = ""
                if t in ("Dialog", "TimerWindow") and path not in paired and path not in seat_pairs:
                    hide = "DialogSetVisible" if t == "Dialog" else "TimerWindowShow"
                    stmt += f' if (!UMS_LoadBool(k+"Live") && {v}>0) {{ {hide}({v},PlayerGroupAll(),false); }}'
            elif expanded and t == "Control" and action in ("Save", "Restore"):
                # List contents must exist before the ordinary selection pass.
                # Prepare has already replayed the writes. Do not clear the selection again.
                stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},true); }}" if save else ""
                if save and path in positioned:
                    stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                    stock_checks.extend([lines[-1],f"    UMSX_CheckStock47(k,{v});"])
                    stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                    stmt = f'if ({v}>0) {{ UMSX_StockPosition47({v}); }} ' + stmt
                if save and path in children:
                    stmt = (f'if ({v}>0) {{ UMS_SaveInt(k+"Child",2); }} '
                            f'else {{ UMS_SaveInt(k+"Child",1); }} ') + stmt
                if save and (path in frames or path in image_recipes):
                    stmt = f'UMS_SaveBool(k+"Live",{v}>0); ' + stmt
            elif expanded and save and t == "Dialog":
                stmt = f'UMS_SaveBool(k+"Live",{v}>0);'
                if path in seat_pairs:
                    stmt += player_images.emit(seat_pairs,path,True)
                if path in paired:
                    stmt += image_pairs.emit(path,paired[path],v,conflicts,True)
                if path in private:
                    stmt += f' if ({v}<=0) {{ UMS_SaveInt(k+"Life",1); }} else {{ UMS_SaveInt(k+"Life",2); }}'
            elif t in UI:
                # Detach cleared slots once. Registering every empty index would
                # fill the runtime registry on sparse dialog/control arrays.
                track = " UMSW_Track(k,@field);" if index_controls and t=="Control" and action=="Refresh" else ""
                stmt = (galaxy("RefreshUI").strip().replace("@track",track)
                        .replace("@kind",t).replace("@field",v).replace("\n","\n"+pad))
            elif path in fixed_triggers and action in ("Save","Restore"):
                error="UMS.Block" if save else "UMS.VerifyError"
                stmt=(galaxy("CheckPermanentTrigger").strip().replace("@error",error)
                      .replace("@field",v).replace("@callback",fixed_triggers[path]))
                if save:
                    from .compiler.subscriptions import checkpoint
                    stmt += checkpoint(path,v,fixed_triggers[path],lines[-1],checks,range_points,player_events,region_events)
            elif path in immediate and action=="Refresh":
                stmt=galaxy("ImmediateTrigger").strip().replace("@field",v).replace("@callback",immediate[path])
            elif t=="trigger" and path in managed_triggers:
                if action=="Restore":
                    stmt=f"{v}=UMS_GetTrigger(k);"
                    if path in reconnect:
                        stmt=f'if ({v}!=UMS_GetTrigger(k)) {{ {stmt} UMSR47_ConnectTimer({v},"{reconnect[path]}"); }}'
                else:
                    stmt=f'if ({v}!=null) {{ UMS_RegisterTrigger(k,{v}); UMSX_OwnTrigger(k,{v},"{managed_triggers[path]}"); }}'
            elif t == "trigger":
                register = "UMS_RegisterTick" if path in tick_triggers else "UMS_RegisterTrigger"
                stmt = f"if ({v}!=null) {{ {register}(k,{v}); }}"
            elif t == "Cutscene":
                stmt = (
                    f"UMS_SaveInt(k,UMS_FilmSlot({v}));"
                    if save
                    else f"if (UMS_LoadInt(k)!=0) {{ {v}=UMS_FilmHandle(UMS_LoadInt(k)); }}"
                )
            elif expanded and t == "TimerWindow":
                if save:
                    stmt = f'UMS_SaveBool(k+"Live",{v}>0); if ({v}>0) {{ UMS_WindowState(k,{v},true); }}'
                else:
                    # TimerWindowLastCreated is process-local. Always target the restored
                    # field, including when reusing an existing window after a rewind.
                    recipe = windows.get(shape(path))
                    skin = ""
                    layers = []
                    if recipe:
                        match = re.fullmatch(
                            r"TimerWindowCreate\((.*?)\); .*? = TimerWindowLastCreated\(\);(.*)",
                            recipe,
                        )
                        if match:
                            owner = arguments(match[1])[0]
                            style = match[2].replace("TimerWindowLastCreated()", v)
                            # Rebinding the timer and switching style rebuild the background.
                            # Reapply authored image types and colors after layout and visibility.
                            layers = re.findall(r"TimerWindowSet(?:Color|ImageType|ProgressColor)\([^;]+;", style)
                            layout = re.sub(r"TimerWindowSet(?:Color|ImageType|ProgressColor)\([^;]+;", "", style)
                            skin = f"TimerWindowSetTimer({v},{owner}); TimerWindowSetTitle({v},{arguments(match[1])[1]});" + layout
                            if "c_timerWindowColorBackground" in style and "c_timerWindowImageBackground" not in style:
                                layers.insert(0, f"TimerWindowSetImageType({v},c_timerWindowImageBackground,c_triggerImageTypeNineSlice);")
                    stmt = f'if ({v}>0 && UMS_LoadBool(k+"Live")) {{ {skin} UMS_WindowState(k,{v},false); {" ".join(layers)} }}'
                if path in checked_windows and action in ("Save","Restore"):
                    stmt+=f' UMSX_PrivateWindow47(k,{v},{checked_windows[path]},{str(save).lower()});'
            elif expanded and t=="actor" and shape(path) in visual_paths:
                stmt=f"UMSV47_Save(k,{v});" if save else f"{v}=UMSV47_Load(k);"
            elif expanded and t=="sound":
                stmt=f"UMS_SaveInt(k,UMSX_SoundSlot({v}));" if save else f"{v}=UMSX_ReplayedSound(UMS_LoadInt(k));"
            elif t=="bitmask":
                stmt=f"UMSA47_SaveMask(k,{v});" if save else f"{v}=UMSA47_LoadMask(k);"
            elif path in geometries:
                circle=str(geometries[path].startswith("RegionCircle")).lower()
                suffix="AttachedShape" if geometries[path].endswith("Attached") else "Shape"
                stmt=f"UMSF47_Save{suffix}(k,{v},{circle});" if save else f"{v}=UMSF47_Rebuild{suffix}(k,{circle},{v});"
            elif path in placed_fields:
                template=galaxy("PlacedFieldSave" if save else "PlacedFieldRestore")
                if save and path in startup_fields:
                    template=template.replace("==0)", "<=1)")
                stmt=template.strip().replace("@field",v)
            elif t in bindings:
                stmt = f"UMS47_{t}Save(k,{v});" if save else f"{v}=UMS47_{t}Load(k,{v});"
            elif path in absent:
                stmt = f'if ({v}!=null) {{ DataTableSetString(true,"UMS.Block","Unknown vision handle {path}"); return; }}'
            elif t in LIVE:
                stmt = f"UMS_{LIVE[t]}(k,{v},{str(save).lower()});"
            elif t == "timer":
                stmt = (
                    f"if ({v}!=null) {{ UMS_SaveBool(k,TimerIsPaused({v})); UMS_SaveInt(k,1); }}"
                    if save
                    else f"if ({v}!=null && UMS_LoadInt(k)==1) {{ TimerPause({v},UMS_LoadBool(k)); }}"
                )
                # An idle timer can be running in the newer timeline. Never resume that interval.
                if expanded and save:
                    stmt = f"UMSX_Timer(k,{v},true); if ({v}!=null) {{ UMS_SaveBool(k,UMSX_TimerPaused({v}) || TimerGetDuration({v})<=0.0); UMS_SaveInt(k,1); }}"
                if expanded and save and path in retire_timers:
                    stmt += " else { UMS_SaveInt(k,-1); }"
                if expanded and not save:
                    stmt = f'if ({v}!=null && UMS_LoadInt(k)==1 && !UMS_LoadBool(k+"Known")) {{ UMSX_SetTimerPause({v},UMS_LoadBool(k)); }}'
                if path in retire_timers and action in ("Save","Restore"):
                    if save:
                        proof = galaxy("TimerSnapshot").strip().replace("@timer",v)
                        stmt += f' if ({v}!=null) {{ {proof} }}'
                    else:
                        proof = galaxy("StartupTimerRestore").strip().replace("@timer",v)
                        stmt += " " + galaxy("PrivateTimerRestore").replace("@timer",v).replace("@proof",proof)
                elif path in startup_timers and action in ("Save","Restore"):
                    proof = galaxy("StartupTimer"+action).strip()
                    if save:
                        proof = proof.replace("@snapshot",galaxy("TimerSnapshot").strip())
                    stmt += " " + proof.replace("@timer",v)
            elif t in ("point", "unitgroup"):
                stmt = (
                    f"UMS_SaveBool(k,{v}!=null); if ({v}!=null) {{ UMS_Save{TYPES[t]}(k,{v}); }}"
                    if save
                    else f"if (UMS_LoadBool(k)) {{ {v}=UMS_Load{TYPES[t]}(k); }} else {{ {v}=null; }}"
                )
            elif t == "datetime":
                from .templates import datetime_io
                stmt = datetime_io(v)[0 if save else 1]
            elif t in TYPES:
                fn = TYPES[t]
                stmt = f"UMS_Save{fn}(k,{v});" if save else f"{v}=UMS_Load{fn}(k);"
                if t=="soundlink" and not save:
                    stmt = f'if (UMS_LoadString(k)!="") {{ {stmt} }} else {{ {v}=umsEmptySound; }}'
                if t == "int" and shape(path) in boards:
                    if save:
                        stmt += f' UMS_SaveInt(k+"Board",UMSX_BoardSlot({v}));'
                    else:
                        stmt = f'if (UMS_LoadInt("BoardSlots")>0) {{ {v}=UMSX_BoardHandle(UMS_LoadInt(k+"Board")); }}'
                    if path in checked_boards:
                        stmt+=f' UMSX_PrivateBoard47(k,{v},{str(save).lower()});'
            elif (
                expanded
                and t == "Objective"
                and shape(path) in goals
                and t not in destroyed_all
            ):
                stmt = f"{v}=UMSX_Objective({v},k,{str(save).lower()});"
            elif expanded and t=="Objective":
                stmt = (galaxy("LiveObjectiveSave" if save else "LiveObjectiveRestore")
                        .strip().replace("@field",v))
            elif t == "Objective":
                stmt = (
                    f"if ({v}>0) {{ UMS_SaveInt(k,ObjectiveGetState({v})+1); }}"
                    if save
                    else f"if ({v}>0 && UMS_LoadInt(k)>0) {{ ObjectiveSetState({v},UMS_LoadInt(k)-1); }}"
                )
            elif t == "playergroup":
                stmt = (
                    f"mask=0; if ({v}==null) {{ mask=-1; }} else {{ p=0; while (p<=15) {{ if (PlayerGroupHasPlayer({v},p)) {{ mask=mask | (1<<p); }} p+=1; }} }} UMS_SaveInt(k,mask);"
                    if save
                    else f"mask=UMS_LoadInt(k); if (mask==-1) {{ {v}=null; }} else {{ {v}=PlayerGroupEmpty(); p=0; while (p<=15) {{ if ((mask & (1<<p))!=0) {{ PlayerGroupAdd({v},UMS_GetMappedPlayer(p)); }} p+=1; }} }}"
                )
            if path in scripts.session_modes and path in fixed_triggers:
                from .compiler.static_refs import mode_guard
                stmt=mode_guard(stmt,scripts.session_modes[path],action,checks,lines[-1])
            if compact:
                # The ordinal spans all dimensions. An unset bit must also undo
                # a value assigned later in the timeline, including localized text.
                key_line = lines.pop()
                mask_key = f'"M{key}"+IntToString(p/30)'
                default = sparse_defaults[t]
                # Empty groups are the usual GUI array initializer. Null is
                # distinct and must survive the round trip as an explicit bit.
                present = (f"{v}==null || UnitGroupCount({v},c_unitCountAll)>0"
                           if t == "unitgroup" else f"{v}!={default}")
                # Every run starts with an explicit RGBA sample, including
                # all-zero/transparent colors. Never infer an engine default.
                if t=="color":
                    present = "p%30==0 || " + " || ".join(
                        f"ColorGetComponent({v},{j})!=ColorGetComponent({default},{j})" for j in range(4))
                bit = "(1<<(p%30))"
                if save:
                    lines += [pad + f"if ({present}) {{", "    " + key_line,
                              pad + f"    scanCost+=31; mask=mask|{bit}; " + stmt, pad + "}",
                              pad + f"if (p%30==29 || p=={slots(loops)-1}) {{ if (mask!=0) {{ UMS_SaveInt({mask_key},mask); }} mask=0; }}"]
                else:
                    lines += [pad + f"if (p%30==0) {{ mask=UMS_LoadInt({mask_key}); }}",
                              pad + f"if ((mask&{bit})!=0) {{", "    " + key_line,
                              pad + "    scanCost+=31; " + stmt, pad + f"}} else {{ {v}={default}; }}"]
                if t=="color":
                    lines.append(pad + f"{default}={v};")
                # Share a yield budget across arrays, including their short tails.
                # Charge more for actual bank I/O than for an empty slot.
                lines += [pad + "p+=1; scanCost+=1;",
                          pad + "if (scanCost>=16384) { Wait(0.0625,c_timeReal); scanCost=0; }"]
            else:
                lines.append(pad + stmt)
            for i, _ in reversed(loops):
                lines.append(pad + i + "+=1;")
                pad = pad[:-4]
                lines.append(pad + "}")
        if isolated_io and action in ("Save","Prepare"):
            # Register every relative target before sampling any child. Rebuild the
            # same lookup after all constructors and before deferred layout.
            if save:
                lines[link_start:link_start]=position_links
            else:
                lines.extend(position_links)
            lines.append("    UMSL47_LinkEnd("+str(save).lower()+");")
        if copies: lines.extend(control_copies.emit(copies,action))
        lines.append("}")
        if labels:
            for j in range(first_line,len(lines)):
                lines[j]=re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),lines[j]).replace("@global@","")
        if user_rows and action in ("Save","Restore"):
            lines[-1:-1] = user_fields.calls(user_rows, 0 if save else 2)
        if expanded and action=="Save":
            from .analysis.catalog_targets import prime_plan
            prime, diagnostics = prime_plan(source)
            lines[-1:-1] = prime
            report.extend(diagnostics)
        lines[-1:-1] = circles.emit(scripts.circle_events,action)
        if event_units and action in ("Save", "Restore"):
            lines[-1:-1] = unit_events.emit(event_units, save)
    counts = [
        sum(row.startswith(mode + "\t") for row in report)
        for mode in ("Supported", "Partial", "Unsupported", "Unstable")
    ]
    summary = "Fields   {} supported   {} partial   {} skipped   {} unstable".format(
        *counts
    )
    if expanded:
        prepare=galaxy("PrepareUI")
        if stock_checks:
            dims=max(len(d) for path,_,d in rows if path in positioned)
            declarations=["    string k;"] + [f"    int i{i};" for i in range(dims)]
            prepare=prepare.replace("    if (!runActions)", "\n".join(declarations)+"\n    if (!runActions)")
            if labels:
                stock_checks=[re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),x).replace("@global@","") for x in stock_checks]
                prepare=re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),prepare)
            prepare=prepare.replace("    UMSX_EndLayout();","    UMSX_EndLayout();\n"+"\n".join(stock_checks))
        lines.append(prepare)
        lines = [
            x.replace("void UMS_AutoPrepare()", "void UMS_AutoPrepareFields()")
            for x in lines
        ]
    callbacks = lifecycle if lifecycle is not None else Lifecycle()
    if expanded:
        lines.extend(
            [
                "// Reject changed fields before the world is touched or a backup is chosen.",
                "bool UMS_AutoCheckFields(bool testConds,bool runActions) {",
                *(["    int p;", "    int mask;"] if shared else []),
                *(["    string k;"] + [f"    int i{i};" for i in range(max((len(a) for path,t,a in rows if t in bindings or path in geometries or path in aliases or path in shared or path in paired or path in rebuild),default=0))] if checks else []),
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
        from .compiler import widget_fades
        widget_fades.emit(lines, callbacks, report, fade_rows, observed, isolated, scripts.external_widgets)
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
