"""Emit field-transfer phases from resolved plans. No AST classification here."""

from .compiler.transfer_plan import FieldLayout, UiBindings, WorldBindings, EventBindings, FieldOutput
from .compiler import live_owners, shared_ui, transfer_phases, transfer_widgets
from .compiler.registered_ui import emit_registered
from .keys import binding_key
from .native import core
from .source import LIVE, TYPES, UI, shape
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
    backend = core.TransferPlan(plan, ui, world)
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
            row, key, v, pad, opening, checks = backend.opening(
                path, t, [(i, str(size)) for i, size in loops], action
            )
            lines.extend(opening)
            output.checks.extend(checks)
            if save and path in ui.dormant:
                sentinel = "c_invalidDialogId" if ui.dormant[path]=="Dialog" else "c_invalidDialogControlId"
                key_line = lines[-1]
                lines.append(pad + f'if ({v}!={sentinel}) {{ DataTableSetString(true,"UMS.Block","Unexpected library widget {path}"); return; }}')
                output.checks.extend([key_line,f'        if (UMS_LoadInt(k)!={sentinel} || {v}!={sentinel}) {{ DataTableSetString(true,"UMS.Block","Unexpected library widget {path}"); return false; }}'])
            handle = backend.handle(row)
            if handle is not None:
                stmt, checks = handle
                output.checks.extend(checks)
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
            else:
                stmt, checks, report = backend.statement(row)
                output.checks.extend(checks)
                output.report.extend(report)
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
            if row.compact:
                # The sparse branch emits the key only for present cells.
                lines.pop()
            lines.extend(row.finish(stmt))
        transfer_phases.finish(lines, action, plan, ui, events, output, first_line, link_start)
