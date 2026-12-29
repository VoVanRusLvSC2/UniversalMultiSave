"""Emit field-transfer phases from resolved plans. No AST classification here."""

from .compiler.transfer_plan import FieldLayout, UiBindings, WorldBindings, EventBindings, FieldOutput
from .compiler import shared_ui
from .native import core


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
    backend = core.TransferPlan(plan, ui, world, events)
    setup = core.TransferSetup(plan, ui, world, events)
    order = core.FieldOrder(plan, ui)
    common, _ = order.indices(False)
    common_rows = [plan.rows[i] for i in common]
    for action in (
        ["Refresh", "Save", "Restore", "Prepare"]
        if plan.expanded
        else ["Refresh", "Save", "Restore"]
    ):
        first_line = len(lines)
        header, links, repairs = setup.header(action)
        lines.extend(header)
        link_offset = links
        ordered, indexed_repairs = common_rows, {}
        if action == "Prepare":
            indices, indexed_repairs = order.indices(True)
            ordered = [plan.rows[i] for i in indices]
        save = action == "Save"
        pending = {}
        if action == "Prepare" and ui.graph.branch_runs:
            pending = core.branch_repairs([path for path, _, _ in ordered], ui.graph)
        for path, t, loops in ordered:
            if t == "region" and path in plan.scripts.union_events:
                continue
            if path in pending:
                lines.extend(pending.pop(path))
            step = backend.route(path, t, [(i, str(size)) for i, size in loops], action)
            if step is None:
                continue
            mode = step.mode
            lines.extend(step.opening)
            if mode == "Inline":
                continue
            if mode == "Shared":
                if action == "Prepare" and ui.shared_recipes and path in ui.shared_recipes.stock:
                    output.stock_checks.append(shared_ui.transfer(
                        path, t, loops, "Readback", False, ui.shared_recipes
                    ))
                lines.append(shared_ui.transfer(path, t, loops, action, plan.index_controls, ui.shared_recipes))
                continue

            key, v, pad, stmt, checks, report = step.payload()
            output.checks.extend(checks)
            output.report.extend(report)
            if mode == "Alias":
                stmt = ui.aliases[path].transfer(action, v, loops, lines[-1], output.checks, plan.conflicts)
            elif mode in ("Registered", "IndexGrid"):
                stmt, guards, readback, links, evidence = core.registered_widget(
                    step, plan, ui, lines[-1], repairs, indexed_repairs
                )
                output.checks.extend(guards)
                output.stock_checks.extend(readback)
                output.position_links.extend(links)
                output.report.extend(evidence)
            elif mode in ("Prepare", "Control", "Window"):
                stmt, guards, readback, evidence = core.surface_widget(backend, step, ui, world, lines[-1])
                output.checks.extend(guards)
                output.stock_checks.extend(readback)
                output.report.extend(evidence)
            elif mode != "Native":
                raise ValueError(f"Unknown transfer mode {mode} for {path}")
            if path in ui.live_links and action in ("Save", "Prepare"):
                stmt, guards = core.live_control(step, stmt, lines[-1], ui)
                output.checks.extend(guards)
            if action in ("Save", "Prepare") and path in ui.graph.image_cells:
                from .compiler.image_cells import emit as emit_cells
                stmt = emit_cells(ui.graph.image_cells[path], path, v, save, stmt, output,
                                  ui.graph.image_defaults.get(path))
            if step.compact:
                # The sparse branch emits the key only for present cells.
                lines.pop()
            lines.extend(step.finish(stmt))
        prime = []
        if save and plan.expanded:
            from .analysis.catalog_targets import prime_plan
            prime, diagnostics = prime_plan(plan.source)
            output.report.extend(diagnostics)
        lines[first_line:] = setup.finish(
            action, lines[first_line:], link_offset, output.position_links, prime
        )
    return setup
