"""Build a phase in dependency order, preserving the pre-layout registration barrier."""
import re

from . import circles, control_copies, dispatch, local_panels, unit_events, user_fields
from .dialogs import order_presets
from ..presentation import binding_key


def begin(lines, action, plan, ui, world, events):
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
        from .panel_shells import guard as shell_guard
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
    return first_line, link_start, repairs


def schedule(action, plan, ui):
    """Stable sorts retain the creation order of unrelated controls."""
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
        from .widget_factory import indexed_siblings, order_families
        ordered = order_families(ordered, ui.rebuild)
        indexed_repairs = indexed_siblings(ordered, ui.rebuild)
    if action == "Prepare" and plan.scripts.delayed_siblings:
        from .widget_factory import order_delayed
        ordered = order_delayed(ordered, ui.scalar, plan.scripts.delayed_siblings)
    if action == "Prepare":
        ordered = ui.graph.order(ordered)
        if getattr(plan.scripts,"panel_templates",None):
            from .widget_slots import order_panel_children
            ordered = order_panel_children(ordered,ui.widget_slots)
        if ui.graph.layout_groups:
            from .layout_groups import ordered as order_groups
            ordered = order_groups(ordered, ui.graph)
        if ui.graph.image_sequences:
            from .image_cells import order_rows
            ordered = order_rows(ordered, ui.graph.image_sequences)
        if ui.shared_recipes and ui.shared_recipes.attached:
            # The scalar builder and independent per-player rows must
            # finish before the shared suffix is rebound in source order.
            ranks = {path:i for i,path in enumerate(ui.shared_recipes.attached,1)}
            ordered = sorted(ordered,key=lambda row:ranks.get(row[0],0))
    return ordered, indexed_repairs


def finish(lines, action, plan, ui, events, output, first_line, link_start):
    save = action == "Save"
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
        from .panel_shells import guard as shell_guard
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
        from ..analysis.catalog_targets import prime_plan
        prime, diagnostics = prime_plan(plan.source)
        lines[-1:-1] = prime
        output.report.extend(diagnostics)
    lines[-1:-1] = circles.emit(plan.scripts.circle_events,action)
    if plan.scripts.local_events:
        from . import local_listeners
        lines[-1:-1] = local_listeners.emit(plan.scripts.local_events,action)
    if plan.scripts.union_events:
        from . import union_listeners
        lines[-1:-1] = union_listeners.emit(plan.scripts.union_events,action)
    if plan.scripts.region_batches:
        from . import region_batches
        lines[-1:-1] = region_batches.emit(plan.scripts.region_batches,action)
    if events.event_units and action in ("Save", "Restore"):
        lines[-1:-1] = unit_events.emit(events.event_units, save)
