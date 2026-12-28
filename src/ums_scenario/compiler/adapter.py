"""Assemble the checkpoint adapter from the same typed plans as field transfer."""

from ..field_emit import transfer
from ..native import core
from .transfer_plan import FieldLayout, UiBindings, WorldBindings, EventBindings, FieldOutput
from ..templates import Lifecycle, galaxy


def render(lines: list[str], plan: FieldLayout, ui: UiBindings, world: WorldBindings,
           events: EventBindings, output: FieldOutput, *, lifecycle, fade_rows, private_images):
    """Emit capture, validation and restore before exposing any callback."""
    setup = transfer(lines, plan, ui, world, events, output)
    report, checks = output.report, output.checks
    expanded, scripts = plan.expanded, plan.scripts
    shared_recipes = ui.shared_recipes
    labels = plan.labels
    graph = ui.graph
    callbacks = lifecycle if lifecycle is not None else Lifecycle()
    if expanded:
        stock = bool(shared_recipes and shared_recipes.stock)
        lines.append(setup.prepare(output.stock_checks, stock, labels))
        lines = [
            "void UMS_AutoPrepareFields() {" if x == "void UMS_AutoPrepare() {" else x
            for x in lines
        ]
        vision = bool(lifecycle and "UMSR47_LoadVision();" in lifecycle.restore)
        if vision:
            report.append("VisionPreflight50\trevealer\tSparse bindings, geometry, owner and shared table")
        lines.extend(setup.validation(
            checks, labels, bool(ui.shared), bool(scripts.static_refs), vision
        ))
        callbacks.bind(24, "UMS_AutoCheckFields")
        from ..verification.ui_contracts import describe_registered_widgets
        describe_registered_widgets(report)
        if graph.registered_windows:
            from ..verification.registered_controls import describe_windows
            describe_windows(report, graph.registered_windows)
        if graph.registered:
            from ..verification.registered_controls import describe
            describe(report, graph.registered)
        for key in sorted(private_images):
            report.append(f"IndexedImageCheck49\tControl\t{key}\t{scripts.private_images[key]}")
        from ..analysis.object_registry import describe_partial
        describe_partial(plan.source, report, scripts.source_evidence, scripts.include_names,
                         cursor_tree=plan.cursor_tree)
        from . import widget_fades
        widget_fades.emit(lines, callbacks, report, fade_rows, ui.observed, ui.isolated, scripts.external_widgets,
                          ui.widget_slots, set(ui.scalar) | set(ui.rebuild), ui.unbound_cells, ui.grids)
    if world.cinema:
        callbacks.bind(21, "UMS_FilmHold")
        callbacks.bind(22, "UMS_FilmReleaseHold")
        callbacks.install.append('UMS_OnLoaded(TriggerCreate("UMS_FilmResume"));')
    template = galaxy("Lifecycle")
    lines.append(template if lifecycle is not None else callbacks.render(template))
    lines = core.prune_fields(lines)
    from ..verification.field_inventory import field_counts
    counts = field_counts(report)
    summary = "Fields   {} supported   {} partial   {} skipped   {} unstable".format(
        counts["Supported"], counts["Partial"], counts["Unsupported"], counts["Unstable"]
    )
    adapter="\n".join(lines).replace("@FIELDS", summary)
    from ..frontend.recovery_ast import verify_worker
    if lifecycle is None:
        verify_worker(adapter)
    return adapter, "\n".join(report) + "\n"
