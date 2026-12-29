"""Assemble the checkpoint adapter from the same typed plans as field transfer."""

from ..field_emit import transfer
from ..native import core
from .transfer_plan import FieldLayout, UiBindings, WorldBindings, EventBindings, FieldOutput
from ..templates import Lifecycle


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
        from ..verification.registered_controls import describe
        describe(report, graph.registered, graph.registered_windows)
        for key in sorted(private_images):
            report.append(f"IndexedImageCheck49\tControl\t{key}\t{scripts.private_images[key]}")
        from ..analysis.object_registry import describe_partial
        describe_partial(plan.source, report, scripts.source_evidence, scripts.include_names,
                         cursor_tree=plan.cursor_tree)
        fades = core.widget_fades(fade_rows, ui, scripts.external_widgets)
        if fades:
            body, notes = fades
            lines.append(body)
            report.extend(notes)
            callbacks.bind(21, "UMSF48_PauseFades")
            callbacks.bind(22, "UMSF48_ResumeFades")
    if world.cinema:
        callbacks.bind(21, "UMS_FilmHold")
        callbacks.bind(22, "UMS_FilmReleaseHold")
        if lifecycle is None:
            callbacks.install.append('UMS_OnLoaded(TriggerCreate("UMS_FilmResume"));')
        else:
            callbacks.bind(20, "UMS_FilmResume")
    inline = vars(callbacks) if lifecycle is None else None
    adapter, audit = core.finish_fields(lines, report, inline)
    if lifecycle is None:
        from ..frontend.recovery_ast import verify_worker
        verify_worker(adapter)
    return adapter, audit
