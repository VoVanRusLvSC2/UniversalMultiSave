"""Build a phase in dependency order, preserving the pre-layout registration barrier."""
from . import circles, control_copies, unit_events, user_fields
from .dialogs import order_presets
from ..native import core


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


def finish(lines, action, plan, ui, events, output, first_line, link_start, footer):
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
    lines.extend(footer)
    if plan.labels:
        lines[first_line:] = core.rename_fields(lines[first_line:], plan.labels)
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
