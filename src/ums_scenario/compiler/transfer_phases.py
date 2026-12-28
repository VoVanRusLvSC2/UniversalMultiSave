"""Build a phase in dependency order, preserving the pre-layout registration barrier."""
from . import circles, control_copies, unit_events, user_fields
from ..native import core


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
