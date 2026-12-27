"""Emit field-transfer phases from resolved plans. No AST classification here."""
from collections.abc import Collection, Mapping, Sequence
from dataclasses import dataclass
import hashlib
import re

from .analysis.globals import ScriptState
from .analysis.ui_graph import UIGraph, grid_key
from .compiler import (circles, control_copies, dispatch, image_pairs, live_owners,
                       local_panels, player_images, shared_ui, unit_events, user_fields)
from .compiler.dialogs import order_presets
from .compiler.window_templates import guarded_constructor
from .presentation import binding_key
from .source import LIVE, TYPES, UI, arguments, shape
from .templates import galaxy


def slots(loops):
    """Count cells across all dimensions, including the scalar case."""
    count = 1
    for _, size in loops:
        count *= int(size)
    return count


@dataclass(frozen=True)
class FieldLayout:
    """Field paths, encoding and collision-free local names."""

    rows: list
    expanded: bool
    revision: str
    schema: str
    index_controls: bool
    color_runs: bool
    sparse: Collection
    sparse_defaults: Mapping
    absent: Collection
    derived: Collection
    conflicts: Collection
    labels: Mapping
    user_rows: Sequence
    scripts: ScriptState
    source: str


@dataclass(frozen=True)
class UiBindings:
    """Live widget routes and mutually exclusive reconstruction strategies."""

    shared_recipes: Mapping
    aliases: Mapping
    isolated_io: bool
    hosts: Collection
    startup_arrays: Collection
    sites: Sequence
    copies: Collection
    seat_children: Collection
    shared: Mapping
    image_recipes: Mapping
    grids: Collection
    isolated: Mapping
    observed: Collection
    empty_controls: set
    dormant: Mapping
    click_ids: Collection
    widget_slots: Mapping
    unbound_cells: Mapping
    rebuild: Mapping
    scalar: Mapping
    loop_children: Mapping
    factory_positions: Collection
    reset_labels: Collection
    children: Mapping
    staged: Mapping
    frames: Mapping
    passive: Collection
    external_layouts: Collection
    transparent: Collection
    seat_pairs: Mapping
    paired: Mapping
    builders: Mapping
    private: Collection
    reset_parents: Collection
    positioned: Collection
    position_panels: Mapping
    graph: "UIGraph"
    raw_controls: Mapping
    decorations: Mapping
    live_links: Mapping
    displaced: Mapping


@dataclass(frozen=True)
class WorldBindings:
    """World, geometry, presentation and timer routes."""

    motion: Collection
    visuals: bool
    visual_paths: Collection
    table_visuals: bool
    track_boards: bool
    cinema: bool
    ai: bool
    geometries: Mapping
    bindings: Mapping
    placed_fields: Collection
    startup_fields: Mapping
    region_args: Mapping
    private_timers: Collection
    retire_timers: Collection
    window_clocks: Mapping
    owned_windows: Collection
    direct_windows: Mapping
    windows: Mapping
    checked_windows: Mapping
    startup_timers: Collection
    boards: Collection
    checked_boards: Collection
    goals: Collection
    destroyed_all: Collection


@dataclass(frozen=True)
class EventBindings:
    """Trigger subscriptions, timer listeners and generated dispatch tables."""

    tables: Sequence
    fixed_triggers: Mapping
    managed_triggers: Mapping
    range_points: Mapping
    player_events: Mapping
    region_events: Mapping
    immediate: Collection
    reconnect: Mapping
    tick_triggers: Collection
    event_units: Collection


@dataclass(frozen=True)
class FieldOutput:
    """Accumulate emitted statements, deferred links and bank checks in dependency order."""

    checks: list
    report: list
    position_links: list
    stock_checks: list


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
        repairs = {}
        if action == "Prepare":
            for index, group in enumerate(plan.scripts.delayed_siblings):
                if all(path in ui.scalar for path in group):
                    repairs.update(dict.fromkeys(group, f"umsSiblingRepair49_{index}"))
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
            *(["    bool umsBranchRepair49=false;"] if action=="Prepare" and ui.graph.branch_runs else []),
            *(f"    bool {name}=false;" for name in sorted(set(repairs.values()))),
            *([f"    int {var}=0;" for var in ui.shared_recipes.retired.values()]
              if ui.shared_recipes and action=="Prepare" else []),
            *(["    int umsSharedNew47=0;"] if ui.shared_recipes and action=="Prepare" else []),
            *(["    color umsPreviousColor47;"] if plan.color_runs and action in ("Save", "Restore") else []),
            *(["    int scanCost=0;"] if plan.sparse and action in ("Save", "Restore") else []),
            *([f"    int slot{i};" for i in range(max(len(item.dimensions) for item in ui.aliases.values()))] if ui.aliases else []),
        ]
        lines += [
            f"    int i{i};"
            for i in range(max((len(a) for _, _, a in plan.rows), default=0))
        ]
        if action=="Restore" and any(t=="soundlink" for _,t,_ in plan.rows):
            lines.append("    soundlink umsEmptySound;")
        if ui.graph.panel_shells and action in ("Save","Prepare"):
            from .compiler.panel_shells import guard as shell_guard
            lines.extend(shell_guard(key,0 if save else 2) for key in ui.graph.panel_shells)
        if ui.graph.family_history and action=="Prepare":
            lines.append("    if (!UMSF50_FamilyHistory(3)) { return; }")
        if action=="Prepare" and len(ui.graph.art_history)>1:
            lines.append("    if (!UMSF49_ArtOrder(3)) { return; }")
        if ui.isolated_io and action in ("Save","Prepare"):
            lines.append("    UMSL47_LinkBegin();")
        lines.extend(local_panels.bind(action,ui.hosts))
        link_start=len(lines)
        if action=="Refresh" and plan.index_controls:
            lines.append("    UMSW_ResetButtons();")
        if action == "Save":
            if ui.startup_arrays:
                lines.append('    if (!UMSF47_StartupSlots(true)) { return; }')
            if plan.revision:
                if not re.fullmatch(r"[a-f0-9]{24}",plan.revision):
                    raise ValueError("Invalid game revision")
                lines.append(f'    UMS_SaveString("MapRevision42","{plan.revision}");')
            lines.append(f'    UMS_SaveString("Bindings19","{plan.schema}");')
        if action == "Restore":
            lines.append(
                f'    if (UMS_LoadString("Bindings19")!="{plan.schema}") {{ DataTableSetString(true,"UMS.FieldReport","Bindings missing or changed. Map variables untouched."); return; }}'
            )
        if action in ("Save","Restore"):
            if ui.graph.family_history:
                phase=0 if save else 2
                lines.append(f"    if (!UMSF50_FamilyHistory({phase})) {{ return; }}")
            lines.extend(dispatch.call(table,0 if save else 2) for table in events.tables)
        if world.motion and action in ("Save","Restore"):
            phase=0 if save else 2
            reason="UMS.Block" if save else "UMS.VerifyError"
            lines.append(f'    if (!UMSF47_RegionMotion({phase})) {{ DataTableSetString(true,"{reason}","Invalid placed region state"); return; }}')
        if world.visuals and action in ("Save","Restore"):
            lines.append("    UMSV47_Begin("+str(save).lower()+");")
            if world.table_visuals:
                lines.append("    UMSV47_TableIO("+str(save).lower()+");")
        if world.track_boards and action in ("Save", "Restore"):
            lines.append("    UMSX_BoardIO(" + str(save).lower() + ");")
        if world.cinema and action in ("Save", "Restore"):
            lines.append("    UMS_Film" + action + "();")
        if world.ai and action in ("Save", "Restore"):
            lines.append("    UMSA_Waves(" + str(save).lower() + ");")
            lines.append("    UMSA_Options(" + str(save).lower() + ");")
        ordered = (
            sorted(plan.rows, key=lambda field: {"timer": 0, "TimerWindow": 2, "Control": 3}.get(field[1], 1))
            if action == "Prepare"
            else plan.rows
        )
        if ui.aliases:
            ordered=sorted(ordered,key=lambda row: row[0] in ui.aliases)
        if plan.derived:
            ordered=sorted(ordered,key=lambda row: row[0] in plan.derived)
        if ui.shared_recipes and action == "Prepare":
            order = {path:i for i,path in enumerate(ui.shared_recipes)}
            ordered = sorted(ordered, key=lambda row: order.get(row[0],len(order)))
        if ui.sites and action == "Prepare":
            ordered = order_presets(ordered, ui.sites)
        indexed_repairs = {}
        if ui.rebuild and action == "Prepare":
            from .compiler.widget_factory import indexed_siblings, order_families
            ordered = order_families(ordered, ui.rebuild)
            indexed_repairs = indexed_siblings(ordered, ui.rebuild)
        if action == "Prepare" and plan.scripts.delayed_siblings:
            from .compiler.widget_factory import order_delayed
            ordered = order_delayed(ordered, ui.scalar, plan.scripts.delayed_siblings)
        if action == "Prepare":
            ordered = ui.graph.order(ordered)
            if getattr(plan.scripts,"panel_templates",None):
                from .compiler.widget_slots import order_panel_children
                ordered = order_panel_children(ordered,ui.widget_slots)
            if ui.graph.layout_groups:
                from .compiler.layout_groups import ordered as order_groups
                ordered = order_groups(ordered, ui.graph)
            if ui.graph.image_sequences:
                from .compiler.image_cells import order_rows
                ordered = order_rows(ordered, ui.graph.image_sequences)
            if ui.shared_recipes and ui.shared_recipes.attached:
                # The scalar builder and independent per-player rows must
                # finish before the shared suffix is rebound in source order.
                ranks = {path:i for i,path in enumerate(ui.shared_recipes.attached,1)}
                ordered = sorted(ordered,key=lambda row:ranks.get(row[0],0))
        pending_runs = dict(ui.graph.branch_runs) if action=="Prepare" else {}
        for path, t, loops in ordered:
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
                     or path in ui.graph.builder_surfaces)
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
            if save and plan.expanded and t == "TimerWindow":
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
                elif path in world.geometries:
                    suffix="AttachedShape" if world.geometries[path].endswith("Attached") else "Shape"
                    valid=f"UMSF47_Valid{suffix}(k,{str(world.geometries[path].startswith('RegionCircle')).lower()})"
                output.checks.extend([lines[-1],f'        if (!{valid}) {{ DataTableSetString(true,"UMS.Block","Invalid {t} reference "+k); return false; }}'])
                for i,size in reversed(loops):
                    output.checks.append(f"        {i}+=1; }}")
            if path in plan.absent and t in ("sound","region"):
                if save:
                    for i,size in loops:
                        output.checks.append(f"        {i}=0; while ({i}<{size}) {{")
                    output.checks.extend([lines[-1],galaxy("NullHandleCheck49").strip().replace("@field",v)])
                    for i,size in reversed(loops):
                        output.checks.append(f"        {i}+=1; }}")
                stmt=galaxy("NullHandleSave49" if save else "NullHandleLoad49").strip().replace("@field",v)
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
            elif path in ui.unbound_cells:
                from .compiler.dialogs import vacant_slot
                stmt = vacant_slot(ui.unbound_cells[path], v, save, loops, lines[-1], output.checks)
                if save:
                    output.report.append(f"VacantSlot48\t{t}\t{path}\t{ui.unbound_cells[path]}")
            elif path in ui.observed:
                stmt=f"UMSL47_Widget(k,{v},{str(t=='Control').lower()},{str(save).lower()});"
                if slot := ui.widget_slots.get(path):
                    if save:
                        output.report.append(slot.evidence(path))
                    stmt = slot.guard(stmt, v, save)
                loop_child = ui.loop_children.get(path)
                if path in ui.rebuild or path in ui.scalar or loop_child:
                    control=str(t=="Control").lower()
                    release=f"UMSL47_DialogDestroy({v});"
                    if loop_child:
                        parent,lo,hi,args = loop_child
                    else:
                        parent,args = ui.scalar[path] if path in ui.scalar else ui.rebuild[path]
                    payload = plan.scripts.loop_payloads.get(path) if loop_child else None
                    if save:
                        from .compiler.dialogs import widget_check
                        from .compiler.widget_factory import validate_snapshot
                        private_image = path in plan.scripts.private_images and path in ui.factory_positions and path in ui.rebuild
                        extra = validate_snapshot(args, require_image=private_image) if path in ui.rebuild else ""
                        if path in ui.graph.registered:
                            native = ui.graph.registered[path][0]
                            extra += f" if (!UMSF49_Registered(k,0,0,{native},true)) {{ return false; }}"
                        if path in ui.graph.registered_windows:
                            extra += " if (!UMSF49_WindowSurface(k,0,true)) { return false; }"
                            output.stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                            output.stock_checks.extend([lines[-1], f"    if (!UMSF49_WindowSurface(k,{v},false)) {{ return false; }}"])
                            output.stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                        if payload:
                            extra += validate_snapshot(("", (payload,), 0))
                            output.report.append(f"LoopPayload50\tControl\t{path}\t{payload}")
                        if loop_child:
                            from .compiler.layer_rows import membership
                            extra=membership(parent, lo, hi, args) + extra
                        widget_check(output.checks, path, parent, loops, lines[-1], extra, static_parent=bool(loop_child))
                        output.report.append(f"WidgetPreflight\t{t}\t{path}\t{parent or '-'}")
                    factory = "DialogCreate"
                    params = ""
                    if path in ui.rebuild:
                        from .compiler.widget_factory import parameters
                        factory, params = parameters(args)
                    live = f"UMSL47_DialogLive({v})"
                    verified = live
                    create = f"{v}=DialogCreate({params}); if ({v}>0) {{ {v}=UMSL47_Claim(k,false,UMSL47_DialogLastCreated()); }}"
                    if parent:
                        if parent.split("[")[0].split(".")[0] in plan.conflicts:
                            parent="@global@"+parent
                        live=f"UMSL47_ImageLive({v})"
                        verified=f"UMSL47_ChildLive({v},{parent})"
                        owner_live = f"UMSL47_DialogLive({parent})"
                        if path in ui.rebuild:
                            # A different slot can reuse the same positive dialog ID.
                            # Only its current stamped owner may create or retire children.
                            owner_key = binding_key(ui.rebuild[path][0], "Dialog")
                            owner_slot = f'"{owner_key}"' + "".join('+"_"+IntToString(' + i + ")" for i, _ in loops)
                            owner_live = f"UMSL47_Owns({owner_slot},false,{parent}) && {owner_live}"
                            verified = f"({owner_live} && {verified})"
                        create=(f"if ({owner_live}) {{ "
                                f"{v}={factory}({parent},{params}); "
                                f"if ({v}>0) {{ {v}=UMSL47_Claim(k,true,UMSL47_DialogControlLastCreated()); }} }}")
                        release=f"UMSL47_ForgetControl({v}); UMSL47_DialogControlDestroy({v});"
                    if loop_child:
                        owner_key=binding_key(parent,"Dialog")
                        guard=f'UMSL47_Owns("{owner_key}",false,{parent}) && UMSL47_DialogLive({parent})'
                        verified=f"({guard} && {verified})"
                        # Layered rows are owned by the parent projection. Never
                        # append a missing image above its siblings.
                        create = (f"if (i0>={lo} && i0<{hi} && {guard}) {{ {args} }}"
                                  if isinstance(args, str) else "")
                    if path in ui.scalar:
                        create = f"UMSX_Scalar{key}();"
                        if parent:
                            owner_key = binding_key(ui.scalar[path][0], "Dialog")
                            guard = f'UMSL47_Owns("{owner_key}",false,{parent}) && UMSL47_DialogLive({parent})'
                            verified = f"({guard} && {verified})"
                            create = f"if ({guard}) {{ {create} }}"
                    if save and path in ui.factory_positions:
                        # Both accesses need current ownership. A parent can be retired
                        # during another family’s restore before the layout pass drains.
                        output.position_links.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                        ref_key=lines[-1].strip().removeprefix("k=").removesuffix(";")
                        output.position_links.append(f"    if (UMSL47_Owns({ref_key},true,{v}) && {verified}) {{ UMSX_Key({ref_key},0,{v}); }} else {{ UMSX_Key({ref_key},0,0); }}")
                        output.position_links.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                        output.stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                        image_check = f" UMSX_CheckStartupImage47(k,{v});" if private_image else ""
                        if path in ui.graph.registered:
                            native = ui.graph.registered[path][0]
                            image_check += f" if (!UMSF49_Registered(k,{v},{parent},{native},false)) {{ return false; }}"
                        output.stock_checks.extend([
                            lines[-1],
                            f'    if (!UMSL48_OwnedReadback(k,{v},UMSL47_Owns(k,true,{v}) && {verified})) {{ return false; }}',
                            f'    if (UMS_LoadInt(k+"Slot47")==2) {{ UMSX_CheckStock47(k,{v});{image_check} }}',
                            '    if (DataTableGetString(true,"UMS.VerifyError")!="") { return false; }',
                        ])
                        output.stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                        stmt=f"UMSX_StockPosition47({v}); " + stmt
                    if save and (payload == "@artwork" or (path in ui.rebuild and (private_image or "@artwork" in args[1]))):
                        stmt = f"UMSL48_CheckArtwork(k,{v}); " + stmt
                    if save and path in ui.graph.registered:
                        native = ui.graph.registered[path][0]
                        if native in {"c_triggerControlTypePulldown", "c_triggerControlTypeListBox"}:
                            stmt = f"UMSF50_ListCapture(k,{v},{native}); " + stmt
                    if save and payload == "@caption":
                        stmt = f"UMSL48_CheckContent(k,{v},true); " + stmt
                    if save and path in ui.rebuild:
                        for marker, flag in (("@caption","true"),("@tint","false")):
                            if marker in args[1]:
                                stmt = f"UMSL48_CheckContent(k,{v},{flag}); " + stmt
                    recipe = galaxy("CaptureWidget" if save else "RebuildWidget")
                    if path in ui.graph.registered_windows:
                        # Keep a null global distinct from the explicit invalid handle.
                        if save:
                            recipe = "UMSF49_SaveEmptyWindow(k,@field); " + recipe
                        else:
                            recipe = recipe.replace("@field=0;", "@field=UMSF49_EmptyWindow(k);")
                    if ui.loop_children and t=="Dialog":
                        from .compiler.layer_rows import guard_window
                        recipe = guard_window(ui.loop_children, path, save, recipe)
                    if path in indexed_repairs:
                        from .compiler.widget_factory import repair_indexed
                        recipe = repair_indexed(indexed_repairs[path], owner_slot, recipe, create)
                    if path in repairs:
                        dirty = repairs[path]
                        recipe = galaxy("SiblingRepair49").replace("@dirty",dirty) + recipe
                        create += f" {dirty}=UMSL47_Owns(k,true,{v}) && {verified};"
                    if not save and path in ui.reset_labels:
                        recipe = galaxy("LabelReset") + recipe
                        stmt += f" UMSL47_LabelApplied(k,{v});"
                    stmt=(recipe
                          .replace("@live",live).replace("@verified",verified)
                          .replace("@field",v).replace("@control",control).replace("@release",release)
                          .replace("@restore",stmt).replace("@capture",stmt).replace("@create",create))
            elif path in ui.isolated:
                stmt=f"UMSL_Widget(k,{v},{ui.isolated[path]},{str(t=='Control').lower()},{str(save).lower()});"
                if slot := ui.widget_slots.get(path):
                    if save:
                        output.report.append(slot.evidence(path))
                    stmt = slot.guard(stmt, v, save)
            elif grid_index:
                stmt = f"if ({v}>0) {{ UMSW_Track(k,{v}); }}"
            elif path in ui.grids:
                stmt=f"if ({v}>0) {{ UMSL_Grid(k,{v},{str(save).lower()}); }}"
            elif plan.expanded and action == "Prepare":
                if t == "Control":
                    stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},false); }}"
                    if path in ui.children:
                        parent = ui.children[path][0]
                        if parent in plan.conflicts:
                            parent = "@global@" + parent
                        child_factory = "UMSX_Child" + binding_key(path, "Control")
                        verify_image=""
                        if path in ui.staged:
                            suffix=ui.staged[path][0].removeprefix("staged_").capitalize()
                            verify_image=f" UMSX_CheckStartup{suffix}47(k,{v});"
                        # 0 = older snapshot without a presence record. Do not
                        # interpret a missing field as an instruction to destroy.
                        stmt = (" ".join(line.strip() for line in galaxy("ChildPrepare").splitlines())
                                .replace("@child",v).replace("@parent",parent).replace("@factory",child_factory)
                                .replace("@restore",stmt).replace("@verify",verify_image))
                        if path in ui.graph.inherited_labels:
                            stmt=(f'{v}=UMSF49_ResetLabel(k,{v},{parent}); '
                                  'if (DataTableGetString(true,"UMS.VerifyError")!="") { return; } ' + stmt)
                    if path in ui.image_recipes:
                        from .analysis.ui_factory import worker_transfer
                        stmt = worker_transfer(v, ui.image_recipes[path])
                    if path in ui.frames:
                        if path in ui.transparent:
                            stmt=f"UMSF49_RestoreTransparent(k,{v});"
                            output.report.append(f"TransparentLayout49\tControl\t{path}\tInherited zero opacity")
                        choices = []
                        for indices, kind, layout in ui.frames[path]:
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
                            output.report.append(f"LayoutBinding\t{kind}\t{path}\t{condition} {layout}")
                        stmt = (
                            f'if (UMS_LoadBool(k+"Live")) {{ {" ".join(choices)} '
                            f'if ({v}<=0) {{ DataTableSetString(true,"UMS.VerifyError","Layout binding missing "+k); }} '
                            f'else {{ {stmt} }} }} '
                            f'else {{ {v}=c_invalidDialogControlId; }}'
                        )
                elif t == "timer":
                    stmt = f"UMSX_Timer(k,{v},false);"
                    if path in world.private_timers:
                        stmt = f"if ({v}==null && UMS_LoadInt(k)==1) {{ {v}=TimerCreate(); }} " + stmt
                    if path in world.retire_timers:
                        stmt = (f"if (UMS_LoadInt(k)==-1 && {v}!=null) {{ UMSX_RetirePrivateTimer({v}); {v}=null; }} "
                                "else " + stmt)
                elif t == "TimerWindow" and path in world.direct_windows:
                    owner = world.direct_windows[path][0]
                    params = ",".join(world.direct_windows[path])
                    stmt = (f'if (UMS_LoadBool(k+"Live")) {{ '
                            f'if ({v}<=0 && {owner}!=null) {{ {v}=TimerWindowCreate({params}); }} '
                            f'else if ({v}>0 && {owner}!=null) {{ TimerWindowSetTimer({v},{owner}); }} '
                            f'}} else if ({v}>0) {{ TimerWindowDestroy({v}); {v}=0; }}')
                elif t=="Dialog" and path in ui.seat_pairs:
                    stmt = player_images.emit(ui.seat_pairs,path,False)
                elif t == "Dialog" and path in ui.paired:
                    stmt = image_pairs.emit(path,ui.paired[path],v,plan.conflicts,False)
                elif t == "Dialog" and path in ui.graph.windows:
                    stmt = f'if ({v}<=0 && UMS_LoadBool(k+"Live")) {{ {v}=UMSF49_ResolveWindow(k,{v}); }}'
                    if path in ui.graph.atomic_windows:
                        axis = "i0" if loops else ""
                        stmt += f' else if (!UMS_LoadBool(k+"Live") && {v}>0) {{ UMSX_Retire{key}({axis}); }}'
                elif t == "Dialog" and path in ui.graph.image_windows:
                    # Replaying the whole builder would create siblings beyond the saved Wait.
                    stmt = (f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {v}=UMSF50_ImageWindow(k,{v}); }} '
                            f'else if (!UMS_LoadBool(k+"Live") && UMS_LoadInt(k+"Life")==1 && {v}>0) {{ UMSX_Retire{key}(); }}')
                elif t == "Dialog" and path in ui.builders:
                    index = "i0" if "[i0]" in path else ""
                    stmt = f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ UMSX_UI{key}({index}); }}'
                    if path in ui.private:
                        stmt += f' else if (!UMS_LoadBool(k+"Live") && UMS_LoadInt(k+"Life")==1 && {v}>0) {{ UMSX_Retire{key}(); }}'
                    if path in ui.graph.art_history:
                        stmt = f'if (!UMSF49_ArtPrepare{key}()) {{ return; }} ' + stmt
                    if path in ui.reset_parents:
                        stmt += f' if (UMS_LoadBool(k+"Live") && {v}>0) {{ UMSX_ResetSuffix{key}(); }}'
                elif t == "TimerWindow" and world.windows.get(shape(path)):
                    stmt = (f'if (UMS_LoadBool(k+"Live") && {v}>0 && UMS_LoadInt(k+"WindowBorder")==0 '
                            f'&& UMSX_WindowBorder({v})!=0) {{ TimerWindowDestroy({v}); {v}=0; }} '
                            f'if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {guarded_constructor(world.windows[shape(path)],v)} }}')
                else:
                    stmt = ""
                if t == "TimerWindow" and shape(path) in world.owned_windows:
                    stmt += f' else if (!UMS_LoadBool(k+"Live")) {{ {v}=UMSF49_RetireWindow(k,{v}); }}'
                elif t in ("Dialog", "TimerWindow") and path not in ui.paired and path not in ui.seat_pairs:
                    hide = "DialogSetVisible" if t == "Dialog" else "TimerWindowShow"
                    stmt += f' if (!UMS_LoadBool(k+"Live") && {v}>0) {{ {hide}({v},PlayerGroupAll(),false); }}'
            elif plan.expanded and t == "Control" and action in ("Save", "Restore"):
                # List contents must exist before the ordinary selection pass.
                # Prepare has already replayed the writes. Do not clear the selection again.
                stmt = f"if ({v}>0) {{ UMSX_Control(k,{v},true); }}" if save else ""
                if save and path in ui.external_layouts:
                    _, kind, layout = next(iter(ui.frames[path]))
                    stmt = f"if (!UMSF49_SaveLayout(k,{v},{kind},{layout})) {{ return; }}"
                    output.report.append(f"ExternalLayout49\t{kind}\t{path}\t{layout}")
                if save and path in ui.position_panels:
                    layout, sized, *control = ui.position_panels[path]
                    probe = "UMSF49_ButtonState" if control else ("UMSF49_SizedPanel" if sized else "UMSF48_PanelState")
                    panel = f'{probe}("{key}",{v},{layout},'
                    output.checks.append(f'        if (!{panel}1)) {{ return false; }}')
                    output.stock_checks.append(f'    if (!{panel}2)) {{ return false; }}')
                if save and path in ui.positioned:
                    output.stock_checks.extend(f"    {i}=0; while ({i}<{size}) {{" for i,size in loops)
                    output.stock_checks.append(lines[-1])
                    if path in ui.children:
                        owner = ui.children[path][0]
                        if owner in plan.conflicts:
                            owner = "@global@" + owner
                        output.stock_checks.append(
                            f"    if (!UMSF48_CheckChildBinding(k,{v},{owner})) {{ return false; }}")
                    output.stock_checks.append(f"    UMSX_CheckStock47(k,{v});")
                    if path in ui.graph.cursor_owners:
                        owner = ui.graph.cursor_owners[path]
                        stamp = binding_key(owner, "Dialog")
                        if owner in plan.conflicts:
                            owner = "@global@" + owner
                        output.stock_checks.append(
                            f'    if (!UMSF49_CursorOwner(k,"{stamp}",{v},{owner},2)) {{ return false; }}')
                    if path in ui.graph.built:
                        native, owner, codec = ui.graph.built[path]
                        if owner in plan.conflicts:
                            owner = "@global@" + owner
                        projected = str(codec == "Raw48").lower()
                        output.stock_checks.append(
                            f"    if (!UMSF49_Built(k,{v},{owner},{native},false,{projected})) {{ return false; }}")
                        if path in ui.graph.grid_anchors:
                            sibling = ui.graph.grid_anchors[path]
                            output.stock_checks.append(
                                f'    if (!UMSF49_GridAnchor(k,{grid_key(sibling)},{sibling},false)) {{ return false; }}')
                        if path in ui.graph.builder_anchors:
                            sibling = ui.graph.builder_anchors[path]
                            stamp = binding_key(sibling, "Control")
                            if sibling in plan.conflicts:
                                sibling = "@global@" + sibling
                            output.stock_checks.append(
                                f'    if (!UMSF49_BuilderAnchor(k,"{stamp}",{sibling},false)) {{ return false; }}')
                    if path in ui.graph.named_anchors:
                        sibling, limit = ui.graph.named_anchors[path]
                        output.stock_checks.append(
                            f'    if (!UMSF49_NamedAnchor(k,{grid_key(sibling)},{v},false,i0<{limit})) {{ return false; }}')
                    if path in ui.graph.profiles:
                        owner = ui.live_links[path]
                        if owner in plan.conflicts:
                            owner = "@global@" + owner
                        if path in ui.graph.fixed_meters:
                            output.stock_checks.append(
                                f"    if (!UMSF50_FixedMeter(k,{v},i0,{ui.graph.fixed_meters[path]},false)) {{ return false; }}")
                        guard = "UMSF50_Meter" if ui.raw_controls[path]=="c_triggerControlTypeProgressBar" else "UMSF49_GraphControl"
                        output.stock_checks.append(
                            f"    if (!{guard}(k,{v},{owner},{ui.raw_controls[path]},false)) {{ return false; }}")
                    if path in ui.graph.scalar_hosts:
                        from .compiler.layout_groups import emit_checks
                        emit_checks(output, path, ui.graph.scalar_hosts[path], plan.conflicts)
                    if path in ui.graph.panel_routes:
                        panel, layout = ui.graph.panel_routes[path]
                        target = binding_key(panel, "Control")
                        output.stock_checks.append(
                            f'    if (!UMSF49_PanelAnchor(k,"{target}",{panel},{layout},false)) {{ return false; }}')
                    if path in ui.graph.samples:
                        output.stock_checks.append(
                            f"    if (!UMSF49_SampleRecord(k,{v},{ui.raw_controls[path]},{ui.graph.samples[path]},false)) {{ return false; }}")
                    if path in ui.decorations:
                        owner = ui.live_links[path]
                        if owner in plan.conflicts:
                            owner = "@global@" + owner
                        output.stock_checks.append(
                            f"    if (!UMSF49_Decoration(k,{v},{owner},{ui.raw_controls[path]},false)) {{ return false; }}")
                    if path in ui.displaced:
                        output.stock_checks.append("    UMSF48_CheckPreviousLayout(k);")
                        if path in ui.graph.profiles:
                            output.stock_checks.append(
                                f"    if (!UMSF49_GraphHistory(k,{owner},{ui.raw_controls[path]},false)) {{ return false; }}")
                    output.stock_checks.extend(f"    {i}+=1; }}" for i,_ in reversed(loops))
                    stmt = f'if ({v}>0) {{ UMSX_StockPosition47({v}); }} ' + stmt
                if save and path in ui.children:
                    parent = ui.children[path][0]
                    parent_key = binding_key(parent, "Dialog")
                    output.checks.append(f'        if (!UMSF48_CheckChildRecord("{key}","{parent_key}")) {{ return false; }}')
                    if path in ui.graph.built:
                        native = ui.graph.built[path][0]
                        output.checks.append(f'        if (!UMSF49_Built("{key}",0,0,{native},true,false)) {{ return false; }}')
                        if path in ui.graph.builder_anchors:
                            stamp = binding_key(ui.graph.builder_anchors[path], "Control")
                            output.checks.append(
                                f'        if (!UMSF49_BuilderAnchor("{key}","{stamp}",0,true)) {{ return false; }}')
                    output.report.append(f"ChildPresence48\tControl\t{path}\t{parent}")
                    if parent in plan.conflicts:
                        parent = "@global@" + parent
                    stmt = (f'if ({v}>0 && ({parent}<=0 || DialogControlGetDialog({v})!={parent})) {{ '
                            f'DataTableSetString(true,"UMS.Block","Control parent mismatch "+k); return; }} '
                            f'if ({v}>0) {{ UMS_SaveInt(k+"Child",2); }} '
                            f'else {{ UMS_SaveInt(k+"Child",1); }} ') + stmt
                if save and (path in ui.frames or path in ui.image_recipes):
                    stmt = f'UMS_SaveBool(k+"Live",{v}>0); ' + stmt
                    if path in ui.passive:
                        probe=f'UMSF49_PassiveLayout("{key}",{v},{kind},{layout},'
                        stmt+=f' if (!{probe}0)) {{ return; }}'
                        output.checks.append(f'        if (!{probe}1)) {{ return false; }}')
                        output.stock_checks.append(f'    if (!{probe}2)) {{ return false; }}')
                        output.report.append(f"PassiveLayout49\t{kind}\t{path}\t{layout}")
                if save and path in ui.position_panels:
                    stmt = f'if (!{panel}0)) {{ return; }} ' + stmt
                if save and path in ui.graph.stock_slots:
                    method=ui.graph.stock_slots[path].symbol(path)
                    stmt = f'if (!{method}(k,{v},i0,0)) {{ return; }} ' + stmt
                if save and path in ui.image_recipes:
                    from .analysis.ui_factory import worker_transfer
                    stmt = worker_transfer(v, ui.image_recipes[path], stmt)
            elif action == "Restore" and t == "Dialog" and path in ui.seat_pairs:
                modal = ui.seat_pairs[path][1][-1]
                stmt = f'if (!UMSF48_PlayerPanel(k,{modal},{v},true)) {{ return; }}'
            elif action == "Restore" and t == "Dialog" and path in ui.graph.builder_surfaces:
                stmt = f'if (!UMSF50_BuilderSurface(k,{v},false)) {{ return; }}'
                for member in ui.graph.conditional_children.get(path, ()):
                    stmt += f' if (!UMSF50_ConditionalPair(k,{v},{member},false)) {{ return; }}'
            elif action == "Restore" and t == "Dialog" and path in ui.graph.private_windows:
                stmt = f'if (!UMSF49_PrivateWindow(k,{v})) {{ return; }}'
                if path in ui.graph.art_history:
                    stmt += f' if (!UMSF49_ArtHistory(k,2,{v})) {{ return; }}'
                    if len(ui.graph.art_history)>1 and path==min(ui.graph.art_history):
                        stmt += " if (!UMSF49_ArtOrder(2)) { return; }"
            elif action == "Restore" and t == "Dialog" and path in ui.graph.fixed_cells:
                cell,_ = ui.graph.fixed_cells[path]
                stmt = (f'if (!UMSF49_VerifyWindow(k,{v})) {{ return; }} '
                        f'if (!UMSF49_FixedCell(k,{v},i0=={cell},false)) {{ return; }}')
            elif action == "Restore" and t == "Dialog" and path in ui.graph.fixed_windows:
                stmt = (f'if (!UMSF49_VerifyWindow(k,{v})) {{ return; }} '
                        f'if (!UMSF49_FixedSurface(k,{v},false)) {{ return; }}')
            elif action == "Restore" and t == "Dialog" and path in ui.graph.windows:
                stmt = f'if (!UMSF49_VerifyWindow(k,{v})) {{ return; }}'
                if path in ui.graph.atomic_windows:
                    stmt += f' if (!UMSF49_FixedCell(k,{v},UMS_LoadBool(k+"Live"),false)) {{ return; }}'
            elif plan.expanded and save and t == "Dialog":
                stmt = f'UMS_SaveBool(k+"Live",{v}>0);'
                if path in ui.graph.atomic_windows:
                    from .compiler.atomic_windows import capture_family
                    stmt += capture_family(output.checks, key, v, ui.graph.atomic_windows[path], loops,
                                           ui.graph.once_windows.get(path))
                if path in ui.graph.fixed_cells:
                    cell,size = ui.graph.fixed_cells[path]
                    output.checks.append(f'    i0=0; while (i0<{size}) {{ '
                                         f'if (!UMSF49_FixedCell("{key}_"+IntToString(i0),{v},i0=={cell},true)) {{ return false; }} '
                                         f'i0+=1; }}')
                elif path in ui.graph.fixed_windows:
                    output.checks.append(f'    if (!UMSF49_FixedSurface("{key}",0,true)) {{ return false; }}')
                if path in ui.seat_pairs:
                    stmt += player_images.emit(ui.seat_pairs,path,True)
                if path in ui.paired:
                    stmt += image_pairs.emit(path,ui.paired[path],v,plan.conflicts,True)
                if path in ui.graph.private_windows:
                    if not ui.graph.private_windows[path]:
                        output.checks.append(f'    if (!UMSF49_ArtRecord("{key}")) {{ return false; }}')
                        if path in ui.graph.art_history:
                            output.checks.append(f'    if (!UMSF49_ArtHistory("{key}",1,0)) {{ return false; }}')
                    previous=None
                    for member in ui.graph.private_windows[path]:
                        child_key=binding_key(member,"Control")
                        output.checks.append(f'    if (!UMSF49_PrivateRecord("{key}","{child_key}")) {{ return false; }}')
                        if previous:
                            output.checks.append(f'    if (!UMSF49_PrivateOrder("{previous}","{child_key}")) {{ return false; }}')
                        previous=child_key
                for member in ui.graph.conditional_children.get(path, ()):
                    stmt += f' if (!UMSF50_ConditionalPair(k,{v},{member},true)) {{ return; }}'
                if path in ui.private:
                    stmt += f' if ({v}<=0) {{ UMS_SaveInt(k+"Life",1); }} else {{ UMS_SaveInt(k+"Life",2); }}'
                    if path in ui.graph.art_history:
                        stmt += " if (!UMSF49_ArtHistory(k,0,0)) { return; }"
                        if len(ui.graph.art_history)>1 and path==min(ui.graph.art_history):
                            stmt += " if (!UMSF49_ArtOrder(0)) { return; }"
            elif t in UI:
                # Detach cleared slots once. Registering every empty index would
                # fill the runtime registry on sparse dialog/control arrays.
                track = " UMSW_Track(k,@field);" if plan.index_controls and t=="Control" and action=="Refresh" else ""
                stmt = (galaxy("RefreshUI").strip().replace("@track",track)
                        .replace("@kind",t).replace("@field",v).replace("\n","\n"+pad))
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
                stmt=f"UMS_SaveInt(k,UMSX_SoundSlot({v}));" if save else f"{v}=UMSX_ReplayedSound(UMS_LoadInt(k));"
            elif t=="bitmask":
                stmt=f"UMSA47_SaveMask(k,{v});" if save else f"{v}=UMSA47_LoadMask(k);"
            elif path in world.geometries and world.geometries[path].startswith("MixedRect49:"):
                stmt=f"UMSF49_MixedSave{key}(k,{v});" if save else f"{v}=UMSF49_MixedLoad{key}(k,{v});"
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
        if ui.isolated_io and action in ("Save","Prepare"):
            # Register every relative target before sampling any child. Rebuild the
            # same lookup after all constructors and before deferred layout.
            if save:
                lines[link_start:link_start]=output.position_links
            else:
                lines.extend(output.position_links)
            lines.append("    UMSL47_LinkEnd("+str(save).lower()+");")
        if ui.copies: lines.extend(control_copies.emit(ui.copies,action))
        if action=="Prepare" and ui.graph.panel_shells:
            lines.extend(shell_guard(key,3) for key in ui.graph.panel_shells)
        if action=="Prepare" and ui.shared_recipes:
            for path,var in ui.shared_recipes.retired.items():
                key=binding_key(path,"Dialog")
                lines.append(f'    if ({var}>0) {{ UMS_RegisterDialog("{key}",0); UMSX_DialogDestroy({var}); }}')
        lines.append("}")
        if plan.labels:
            for j in range(first_line,len(lines)):
                lines[j]=re.sub(r"(?<![.@])\b\w+\b",lambda m:plan.labels.get(m[0],m[0]),lines[j]).replace("@global@","")
        if plan.user_rows and action in ("Save","Restore"):
            lines[-1:-1] = user_fields.calls(plan.user_rows, 0 if save else 2)
        if plan.expanded and action=="Save":
            from .analysis.catalog_targets import prime_plan
            prime, diagnostics = prime_plan(plan.source)
            lines[-1:-1] = prime
            output.report.extend(diagnostics)
        lines[-1:-1] = circles.emit(plan.scripts.circle_events,action)
        if plan.scripts.region_batches:
            from .compiler import region_batches
            lines[-1:-1] = region_batches.emit(plan.scripts.region_batches,action)
        if events.event_units and action in ("Save", "Restore"):
            lines[-1:-1] = unit_events.emit(events.event_units, save)
