"""Emit field-transfer phases from resolved plans. No AST classification here."""
import hashlib
import re

from .compiler.transfer_plan import FieldLayout, UiBindings, WorldBindings, EventBindings, FieldOutput
from .compiler import live_owners, shared_ui, transfer_phases, transfer_widgets
from .compiler.registered_ui import emit_registered
from .presentation import binding_key
from .source import LIVE, TYPES, UI, arguments, shape
from .templates import galaxy


def slots(loops):
    """Count cells across all dimensions, including the scalar case."""
    count = 1
    for _, size in loops:
        count *= int(size)
    return count


def transfer(lines: list[str], plan: FieldLayout,
             ui: UiBindings,
             world: WorldBindings,
             events: EventBindings,
             output: FieldOutput):
    """Register handles, capture, restore values and prepare dependent objects."""
    for action in (
        ["Refresh", "Save", "Restore", "Prepare"]
        if plan.expanded
        else ["Refresh", "Save", "Restore"]
    ):
        first_line, link_start, repairs = transfer_phases.begin(lines, action, plan, ui, world, events)
        ordered, indexed_repairs = transfer_phases.schedule(action, plan, ui)
        save = action == "Save"
        pending_runs = dict(ui.graph.branch_runs) if action=="Prepare" else {}
        for path, t, loops in ordered:
            if t=="region" and path in plan.scripts.union_events:
                continue
            for helper, runs in list(pending_runs.items()):
                if any(path in members for _, _, _, members in runs):
                    from .compiler.branch_factories import ordered_repair
                    lines.extend(ordered_repair(runs, ui.graph.built))
                    del pending_runs[helper]
            if path in ui.copies or (action=="Prepare" and path in ui.seat_children): continue
            if path in ui.graph.player_heads:
                if save:
                    ident = binding_key(path, t)
                    lines.append(f'    if (!UMSF49_Head{ident}(0)) {{ return; }}')
                continue
            if path in ui.graph.selectors:
                if save:
                    ident = binding_key(path, "Control")
                    lines.append(f'    if (!UMSF49_Selector{ident}(0)) {{ return; }}')
                continue
            if path in ui.graph.delayed_clicks:
                if save:
                    key = binding_key(path, "Control")
                    lines.append(f'    UMS_SaveInt("{key}",1+UMSF49_Matches{key}({path}));')
                continue
            if path in ui.shared:
                if action=="Prepare" and ui.shared_recipes and path in ui.shared_recipes.stock:
                    output.stock_checks.append(shared_ui.transfer(path,t,loops,"Readback",False,ui.shared_recipes))
                lines.append(shared_ui.transfer(path, t, loops, action, plan.index_controls, ui.shared_recipes))
                continue
            if (path in plan.derived or path in plan.scripts.static_refs or path in plan.scripts.literal_handles) and action not in ("Save","Restore"):
                continue
            if path in ui.image_recipes and action not in ("Save","Prepare"):
                continue
            grid_index = path in ui.grids and plan.index_controls and action == "Refresh"
            slot_index = (action=="Refresh" and plan.index_controls and t=="Control"
                          and (path in ui.rebuild or (path in ui.observed and shape(path) in plan.scripts.borrowed_controls)))
            if not grid_index and not slot_index and (path in ui.grids or path in ui.isolated or path in ui.observed or shape(path) in plan.scripts.external_widgets) and action not in ("Save","Prepare"):
                continue
            if t=="TimerWindow" and path in plan.absent and action not in ("Save","Restore"):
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
            elif plan.expanded and (
                t == "Dialog"
                and (action in ("Save", "Prepare") or path in ui.seat_pairs or path in ui.graph.windows
                     or path in ui.graph.fixed_windows or path in ui.graph.private_windows
                     or path in ui.graph.builder_surfaces or path in ui.paired)
                or t == "Control"
                and action in ("Save", "Prepare")
            ):
                pass
            elif (
                path not in events.fixed_triggers and path not in events.managed_triggers and path not in plan.derived and path not in plan.scripts.static_refs and path not in plan.scripts.literal_handles
                and t not in TYPES
                and not (plan.expanded and t=="sound")
                and not (world.visuals and t=="actor" and shape(path) in world.visual_paths)
                and path not in world.geometries and t not in world.bindings
                and path not in plan.absent
                and t not in LIVE
                and t not in {"Objective", "playergroup", "timer", "text", "bitmask"}
                and not (world.cinema and t == "Cutscene")
            ):
                continue
            key = "A" + hashlib.sha256((path + t).encode()).hexdigest()[:16]
            pad = "    "
            compact = path in plan.sparse and action in ("Save", "Restore")
            if compact:
                lines += ["    p=0;", "    mask=0;"]
            for i, size in loops:
                lines += [pad + i + "=0;", pad + f"while ({i}<{size}) {{"]
                pad += "    "
            root_name = re.match(r"\w+",path)[0]
            v = ("@global@" if root_name in plan.conflicts else "") + path
            lines.append(
                pad
                + 'k="'
                + key
                + '"'
                + "".join('+"_"+IntToString(' + i + ")" for i, _ in loops)
                + ";"
            )
            if save and path in world.checked_boards:
                for i, size in loops:
                    output.checks.append(f"        {i}=0; while ({i}<{size}) {{")
                output.checks.extend([lines[-1], '        if (!UMSF50_BoardRecord(k)) { DataTableSetString(true,"UMS.Block","Invalid scoreboard record "+k); return false; }'])
                for i, size in reversed(loops):
                    output.checks.append(f"        {i}+=1; }}")
            if save and plan.expanded and t == "TimerWindow" and path not in plan.absent:
                for i, size in loops:
                    output.checks.append(f"        {i}=0; while ({i}<{size}) {{")
                output.checks.extend([lines[-1], '        if (!UMSF49_TimerWindowRecord(k)) { DataTableSetString(true,"UMS.Block","Invalid timer window record "+k); return false; }'])
                if shape(path) in world.owned_windows:
                    output.checks.append('        if (!UMSF49_WindowVacancy(k)) { DataTableSetString(true,"UMS.Block","Invalid window vacancy "+k); return false; }')
                if path in world.window_clocks and "." in path:
                    output.checks.append('        if (!UMSF50_WindowTitle(k)) { DataTableSetString(true,"UMS.Block","Missing window title "+k); return false; }')
                for i, size in reversed(loops):
                    output.checks.append(f"        {i}+=1; }}")
            if save and path in ui.dormant:
                sentinel = "c_invalidDialogId" if ui.dormant[path]=="Dialog" else "c_invalidDialogControlId"
                key_line = lines[-1]
                lines.append(pad + f'if ({v}!={sentinel}) {{ DataTableSetString(true,"UMS.Block","Unexpected library widget {path}"); return; }}')
                output.checks.extend([key_line,f'        if (UMS_LoadInt(k)!={sentinel} || {v}!={sentinel}) {{ DataTableSetString(true,"UMS.Block","Unexpected library widget {path}"); return false; }}'])
            if save and path not in plan.absent and path not in world.region_args and (t in world.bindings or path in world.geometries) and path not in plan.scripts.static_refs:
                for i,size in loops:
                    output.checks.append(f"        {i}=0; while ({i}<{size}) {{")
                args = f"k,{v}" if t == "bank" else "k"
                valid=f"UMS47_{t}Valid({args})"
                if path in world.placed_fields:
                    valid="(UMS_LoadInt(k)>0 && UMS47_regionValid(k))"
                    if path in world.startup_fields:
                        valid=f"({v}!=null && UMS_LoadInt(k)==UMSF47_RegionKey({v}) && UMS47_regionValid(k))"
                if path in world.geometries and world.geometries[path].startswith("MixedRect49:"):
                    valid=f"UMSF49_MixedValid{key}(k)"
                elif world.geometries.get(path,"").startswith("Scope50:"):
                    valid=f"UMSF50_ScopeCheck{key}(k)"
                elif path in world.geometries and world.geometries[path].startswith("Family50:"):
                    from .compiler.shape_families import arguments as area_args
                    valid=f"UMSF50_CheckArea(k,{area_args(world.geometries[path])})"
                elif path in world.geometries:
                    suffix="AttachedShape" if world.geometries[path].endswith("Attached") else "Shape"
                    valid=f"UMSF47_Valid{suffix}(k,{str(world.geometries[path].startswith('RegionCircle')).lower()})"
                output.checks.extend([lines[-1],f'        if (!{valid}) {{ DataTableSetString(true,"UMS.Block","Invalid {t} reference "+k); return false; }}'])
                for i,size in reversed(loops):
                    output.checks.append(f"        {i}+=1; }}")
            if path in plan.absent and t in ("sound","region","TimerWindow"):
                from .compiler.empty_handles import emit as empty_transfer
                stmt = empty_transfer(t, v, loops, lines[-1], output.checks, save)
            elif path in plan.derived:
                if save:
                    output.checks.extend([lines[-1],galaxy("LiteralHandleCheck").rstrip()])
                owner=plan.derived[path]
                factory="ActorScopeFromUnit" if t=="actorscope" else "UMS47_ResolveWave"
                stmt=galaxy("UnitHandleSave" if save else "UnitHandleLoad").strip()
                if t=="wave" and not save:
                    stmt=stmt.replace("@factory(@owner)", "@factory(@owner,k)")
                stmt=stmt.replace("@capture",galaxy("WaveCapture") if t=="wave" else "")
                stmt=stmt.replace("@verify",galaxy("WaveVerify") if t=="wave" else "")
                stmt=stmt.replace("@field",v).replace("@factory",factory)
                stmt=stmt.replace("@owner",("@global@" if owner in plan.conflicts else "")+owner)
            elif path in plan.scripts.literal_handles:
                if save:
                    stmt = galaxy("LiteralHandleSave").strip().replace("@field",v)
                    output.checks.extend([lines[-1],galaxy("LiteralHandleCheck").rstrip()])
                else:
                    stmt = galaxy("LiteralHandleLoad").strip().replace("@field",v).replace("@factory",plan.scripts.literal_handles[path])
            elif path in plan.scripts.static_refs:
                from .compiler.static_refs import checkpoint_ref
                stmt=checkpoint_ref(t,v,plan.scripts.static_refs[path],save,output.checks,lines[-1])
                if save and path in plan.scripts.area_aliases:
                    from .compiler.region_aliases import witness
                    stmt += " " + witness(v,plan.scripts.static_refs[path],output.checks,lines[-1])
            elif path in ui.click_ids:
                if action == "Save":
                    stmt = f"UMS_SaveInt(k,{v});"
                elif action == "Prepare":
                    stmt = f"if (libA55E0401_gv_ums_sameSession) {{ {v}=UMS_LoadInt(k); }} else {{ {v}=c_invalidDialogControlId; }}"
                else:
                    stmt = ""
            elif path in ui.aliases:
                stmt = ui.aliases[path].transfer(action, v, loops, lines[-1], output.checks, plan.conflicts)
            elif shape(path) in plan.scripts.external_widgets:
                stmt=f'UMSL47_ExternalWidget(k,{v},{str(t=="Control").lower()},{str(save).lower()});'
            elif slot_index:
                if path not in ui.rebuild:
                    output.report.append(f"BorrowedControl48\t{path}\t{key}")
                stmt=f"if (UMSL47_Owns(k,true,{v})) {{ UMSW_Track(k,{v}); }}"
            elif (path in ui.unbound_cells or path in ui.observed or path in ui.isolated
                  or grid_index or path in ui.grids):
                stmt = emit_registered(plan, ui, output, path, t, v, loops, key, lines[-1],
                                       save=save, repairs=repairs, indexed_repairs=indexed_repairs,
                                       grid_index=grid_index)
            elif plan.expanded and action == "Prepare":
                stmt = transfer_widgets.prepare(plan, ui, world, output, path, t, loops, key, v)
            elif plan.expanded and t == "Control" and action in ("Save", "Restore"):
                stmt = transfer_widgets.control(lines, plan, ui, output, path, loops, key, v, save)
            elif t in UI:
                stmt = transfer_widgets.window(plan, ui, output, path, t, loops, key, v, pad, action)
            elif path in events.fixed_triggers and action in ("Save","Restore"):
                error="UMS.Block" if save else "UMS.VerifyError"
                stmt=(galaxy("CheckPermanentTrigger").strip().replace("@error",error)
                      .replace("@field",v).replace("@callback",events.fixed_triggers[path]))
                if save:
                    from .compiler.subscriptions import checkpoint
                    if path in plan.scripts.named_inputs:
                        from .compiler.named_inputs import template as named_template
                        number,_,size,_ = plan.scripts.named_inputs[path]
                        output.checks.extend([lines[-1],named_template("NamedInputCheck50",number,v,size)])
                        stmt += "\n"+named_template("NamedInputSave50",number,v,size)
                    if path in plan.scripts.unit_inputs:
                        from .compiler.key_inputs import template as unit_template
                        number = plan.scripts.unit_inputs[path][0]
                        output.checks.extend([lines[-1],unit_template("UnitInputCheck50",number,v)])
                        stmt += "\n"+unit_template("UnitInputSave50",number,v)
                    if path in plan.scripts.key_inputs:
                        from .compiler.key_inputs import template as key_template
                        number = plan.scripts.key_inputs[path][0]
                        output.checks.extend([lines[-1],key_template("KeyInputCheck50",number,v)])
                        stmt += "\n"+key_template("KeyInputSave50",number,v)
                    stmt += checkpoint(path,v,events.fixed_triggers[path],lines[-1],output.checks,events.range_points,events.player_events,events.region_events)
            elif path in events.immediate and action=="Refresh":
                stmt=galaxy("ImmediateTrigger").strip().replace("@field",v).replace("@callback",events.immediate[path])
            elif t=="trigger" and path in events.managed_triggers:
                if action=="Restore":
                    stmt=f"{v}=UMS_GetTrigger(k);"
                    if path in events.reconnect:
                        stmt=f'if ({v}!=UMS_GetTrigger(k)) {{ {stmt} UMSR47_ConnectTimer({v},"{events.reconnect[path]}"); }}'
                else:
                    stmt=f'if ({v}!=null) {{ UMS_RegisterTrigger(k,{v}); UMSX_OwnTrigger(k,{v},"{events.managed_triggers[path]}"); }}'
            elif t == "trigger":
                register = "UMS_RegisterTick" if path in events.tick_triggers else "UMS_RegisterTrigger"
                stmt = f"if ({v}!=null) {{ {register}(k,{v}); }}"
            elif t == "Cutscene":
                stmt = (
                    f"UMS_SaveInt(k,UMS_FilmSlot({v}));"
                    if save
                    else f"if (UMS_LoadInt(k)!=0) {{ {v}=UMS_FilmHandle(UMS_LoadInt(k)); }}"
                )
            elif plan.expanded and t == "TimerWindow":
                if save:
                    stmt = f'UMS_SaveBool(k+"Live",{v}>0); if ({v}>0) {{ UMS_WindowState(k,{v},true); }}'
                else:
                    # TimerWindowLastCreated is process-local. Always target the restored
                    # field, including when reusing an existing window after a rewind.
                    recipe = world.windows.get(shape(path))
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
                            bind = (f"UMSF49_WindowClock(k,{v},{owner},false);" if path in world.window_clocks
                                    else f"TimerWindowSetTimer({v},{owner});")
                            skin = bind + f" TimerWindowSetTitle({v},{arguments(match[1])[1]});" + layout
                            if "c_timerWindowColorBackground" in style and "c_timerWindowImageBackground" not in style:
                                layers.insert(0, f"TimerWindowSetImageType({v},c_timerWindowImageBackground,c_triggerImageTypeNineSlice);")
                    stmt = f'if ({v}>0 && UMS_LoadBool(k+"Live")) {{ {skin} UMS_WindowState(k,{v},false); {" ".join(layers)} }}'
                if save and path in world.window_clocks:
                    stmt += f' UMSF49_WindowClock(k,{v},{world.window_clocks[path]},true);'
                if shape(path) in world.owned_windows:
                    if save:
                        stmt += f' if ({v}<=0) {{ UMS_SaveInt(k+"Vacant49",{v}); }}'
                    else:
                        stmt += f' UMSF49_CheckWindowPresence(k,{v});'
                if path in world.checked_windows and action in ("Save","Restore"):
                    stmt+=f' UMSX_PrivateWindow47(k,{v},{world.checked_windows[path]},{str(save).lower()});'
            elif plan.expanded and t=="actor" and shape(path) in world.visual_paths:
                stmt=f"UMSV47_Save(k,{v});" if save else f"{v}=UMSV47_Load(k);"
            elif plan.expanded and t=="sound":
                if save:
                    output.checks.extend(f"        {i}=0; while ({i}<{size}) {{" for i,size in loops)
                    output.checks.extend([lines[-1], '        if (!UMSF50_SoundRecord(k)) { DataTableSetString(true,"UMS.Block","Invalid sound record "+k); return false; }'])
                    output.checks.extend(f"        {i}+=1; }}" for i,_ in reversed(loops))
                    sizes = ",".join(str(size) for _,size in loops) or "-"
                    output.report.append(f"SoundRecord50\tsound\t{path}\t{sizes}")
                stmt=f"UMS_SaveInt(k,UMSX_SoundSlot({v}));" if save else f"{v}=UMSX_ReplayedSound(UMS_LoadInt(k));"
            elif t=="bitmask":
                stmt=f"UMSA47_SaveMask(k,{v});" if save else f"{v}=UMSA47_LoadMask(k);"
            elif path in world.geometries and world.geometries[path].startswith("MixedRect49:"):
                stmt=f"UMSF49_MixedSave{key}(k,{v});" if save else f"{v}=UMSF49_MixedLoad{key}(k,{v});"
            elif world.geometries.get(path,"").startswith("Scope50:"):
                stmt=f"UMSF50_ScopeSave{key}(k,{v});" if save else f"{v}=UMSF50_ScopeLoad{key}(k,{v});"
            elif path in world.geometries and world.geometries[path].startswith("Family50:"):
                from .compiler.shape_families import arguments as area_args
                args = area_args(world.geometries[path])
                stmt = f"UMSF50_SaveArea(k,{v},{args});" if save else f"{v}=UMSF50_LoadArea(k,{v},{args});"
            elif path in world.geometries and world.geometries[path].startswith("Union49:"):
                stmt = (f"UMSF47_SaveShape(k,{v},false);" if save else
                        f"{v}=UMSF49_Union{binding_key(path,'region')}(k,{v});")
            elif path in world.geometries:
                circle=str(world.geometries[path].startswith("RegionCircle")).lower()
                suffix="AttachedShape" if world.geometries[path].endswith("Attached") else "Shape"
                stmt=f"UMSF47_Save{suffix}(k,{v},{circle});" if save else f"{v}=UMSF47_Rebuild{suffix}(k,{circle},{v});"
            elif path in world.region_args:
                from .compiler.regions import argument_guard
                if save:
                    output.checks.extend([lines[-1],argument_guard("Check",v,world.region_args[path])])
                stmt=argument_guard("Save" if save else "Load",v,world.region_args[path])
            elif path in world.placed_fields:
                template=galaxy("PlacedFieldSave" if save else "PlacedFieldRestore")
                if save and path in world.startup_fields:
                    template=template.replace("==0)", "<=1)")
                stmt=template.strip().replace("@field",v)
            elif t in world.bindings:
                stmt = f"UMS47_{t}Save(k,{v});" if save else f"{v}=UMS47_{t}Load(k,{v});"
            elif path in plan.absent:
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
                if plan.expanded and save:
                    stmt = f"UMSX_Timer(k,{v},true); if ({v}!=null) {{ UMS_SaveBool(k,UMSX_TimerPaused({v}) || TimerGetDuration({v})<=0.0); UMS_SaveInt(k,1); }}"
                if plan.expanded and save and path in world.retire_timers:
                    stmt += " else { UMS_SaveInt(k,-1); }"
                if plan.expanded and not save:
                    stmt = f'if ({v}!=null && UMS_LoadInt(k)==1 && !UMS_LoadBool(k+"Known")) {{ UMSX_SetTimerPause({v},UMS_LoadBool(k)); }}'
                if path in world.retire_timers and action in ("Save","Restore"):
                    if save:
                        proof = galaxy("TimerSnapshot").strip().replace("@timer",v)
                        stmt += f' if ({v}!=null) {{ {proof} }}'
                    else:
                        proof = galaxy("StartupTimerRestore").strip().replace("@timer",v)
                        stmt += " " + galaxy("PrivateTimerRestore").replace("@timer",v).replace("@proof",proof)
                elif path in world.startup_timers and action in ("Save","Restore"):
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
            elif path in ui.empty_controls:
                if save:
                    stmt = f"if (!UMSF50_EmptyControl(k,{v},0)) {{ return; }}"
                    output.checks.extend([lines[-1], f"        if (!UMSF50_EmptyControl(k,{v},1)) {{ return false; }}"])
                else:
                    stmt = f"{v}=UMSF50_EmptyValue(k); if (!UMSF50_EmptyControl(k,{v},2)) {{ return; }}"
            elif plan.expanded and path in plan.scripts.clock_ages:
                timer = plan.scripts.clock_ages[path]
                if save:
                    stmt = f"if (!UMSF50_SaveAge(k,{timer},{v})) {{ return; }}"
                    output.checks.extend([
                        f"    i0=0; while (i0<{loops[0][1]}) {{",
                        lines[-1],
                        f"        if (!UMSF50_CheckAge(k,{timer})) {{ return false; }}",
                        "        i0+=1; }",
                    ])
                else:
                    stmt = f"{v}=UMSF50_LoadAge(k,{timer});"
            elif t == "datetime":
                from .templates import datetime_io
                stmt = datetime_io(v)[0 if save else 1]
            elif t in TYPES:
                fn = TYPES[t]
                stmt = f"UMS_Save{fn}(k,{v});" if save else f"{v}=UMS_Load{fn}(k);"
                if t=="soundlink" and not save:
                    stmt = f'if (UMS_LoadString(k)!="") {{ {stmt} }} else {{ {v}=umsEmptySound; }}'
                if t == "int" and shape(path) in world.boards:
                    if save:
                        stmt += f' UMS_SaveInt(k+"Board",UMSX_BoardSlot({v}));'
                    else:
                        stmt = f'if (UMS_LoadInt("BoardSlots")>0) {{ {v}=UMSX_BoardHandle(UMS_LoadInt(k+"Board")); }}'
                    if path in world.checked_boards:
                        stmt+=f' UMSX_PrivateBoard47(k,{v},{str(save).lower()});'
            elif (
                plan.expanded
                and t == "Objective"
                and shape(path) in world.goals
                and t not in world.destroyed_all
            ):
                stmt = f"{v}=UMSX_Objective({v},k,{str(save).lower()});"
                if not save and shape(path) in world.member_goals:
                    stmt += f" UMSF50_CheckObjective(k,{v});"
            elif plan.expanded and t=="Objective":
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
            if path in ui.live_links and action in ("Save","Prepare"):
                parent = ui.live_links[path]
                native_kind = ui.raw_controls.get(path)
                if save:
                    live_owners.preflight(output.checks, lines[-1], path, parent, loops, native_kind,
                                          parent in ui.builders, path in ui.displaced, ui.graph.edges.get(path), path in ui.graph.profiles, path in ui.graph.built,
                                          ui.graph.samples.get(path,0), ui.graph.panel_routes.get(path), path in ui.graph.cursor_owners,
                                          ui.graph.grid_anchors.get(path), ui.graph.named_anchors.get(path), ui.graph.fixed_meters.get(path))
                    if path in ui.graph.samples:
                        stmt = f"if (!UMSF49_SampleLive(k,{v},{native_kind},{ui.graph.samples[path]})) {{ return; }} " + stmt
                    if path in ui.decorations:
                        output.checks.append(f'        if (!UMSF49_Decoration(k,0,0,{native_kind},true)) {{ return false; }}')
                stmt = live_owners.guard(stmt, v, parent, save, native_kind, path in ui.displaced,
                                         path in ui.graph.cursor_owners)
            if action in ("Save", "Prepare") and path in ui.graph.image_cells:
                from .compiler.image_cells import emit as emit_cells
                stmt = emit_cells(ui.graph.image_cells[path], path, v, save, stmt, output,
                                  ui.graph.image_defaults.get(path))
            if path in plan.scripts.session_modes and path in events.fixed_triggers:
                from .compiler.static_refs import mode_guard
                stmt=mode_guard(stmt,plan.scripts.session_modes[path],action,output.checks,lines[-1])
            if compact:
                # The ordinal spans all dimensions. An unset bit must also undo
                # a value assigned later in the timeline, including localized text.
                key_line = lines.pop()
                mask_key = f'"M{key}"+IntToString(p/30)'
                default = plan.sparse_defaults[t]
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
        transfer_phases.finish(lines, action, plan, ui, events, output, first_line, link_start)
