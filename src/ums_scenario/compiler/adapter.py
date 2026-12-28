"""Assemble the checkpoint adapter from the same typed plans as field transfer."""
import re

from ..field_emit import transfer
from .transfer_plan import FieldLayout, UiBindings, WorldBindings, EventBindings, FieldOutput
from ..templates import Lifecycle, galaxy


def render(lines: list[str], plan: FieldLayout, ui: UiBindings, world: WorldBindings,
           events: EventBindings, output: FieldOutput, *, lifecycle, fade_rows, private_images):
    """Emit capture, validation and restore before exposing any callback."""
    transfer(lines, plan, ui, world, events, output)
    report, checks = output.report, output.checks
    expanded, scripts = plan.expanded, plan.scripts
    shared_recipes = ui.shared_recipes
    revision, schema = plan.revision, plan.schema
    labels = plan.labels
    graph = ui.graph
    stock_checks = output.stock_checks
    if expanded:
        # A check may come from any emitter, including nested array claims.
        # Derive the local index set once instead of maintaining two partial
        # lists of emitters which silently miss newly added array families.
        check_rank=max((len(dims) for _,_,dims in plan.rows), default=0)
        prepare=galaxy("PrepareUI")
        if stock_checks:
            dims=check_rank
            if shared_recipes and shared_recipes.stock:
                dims=max(dims,1)
            declarations=["    string k;"] + [f"    int i{i};" for i in range(dims)]
            if shared_recipes and shared_recipes.stock:
                declarations.extend(["    int p;", "    int mask;"])
            prepare=prepare.replace("    if (!runActions)", "\n".join(declarations)+"\n    if (!runActions)")
            if labels:
                stock_checks=[re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),x).replace("@global@","") for x in stock_checks]
                prepare=re.sub(r"(?<![.@])\b\w+\b",lambda m:labels.get(m[0],m[0]),prepare)
        if prepare.count("    // @stock_checks") != 1:
            raise ValueError("Expected one UI readback insertion point")
        prepare=prepare.replace("    // @stock_checks","\n".join(stock_checks))
        lines.append(prepare)
        lines = [
            x.replace("void UMS_AutoPrepare()", "void UMS_AutoPrepareFields()")
            for x in lines
        ]
    if expanded and lifecycle and "UMSR47_LoadVision();" in lifecycle.restore:
        checks.append('        if (!UMSR47_ValidateVision()) { DataTableSetString(true,"UMS.Block","Invalid vision snapshot"); return false; }')
        report.append("VisionPreflight50\trevealer\tSparse bindings, geometry, owner and shared table")
    callbacks = lifecycle if lifecycle is not None else Lifecycle()
    if expanded:
        lines.extend(
            [
                "// Reject changed fields before the world is touched or a backup is chosen.",
                "bool UMS_AutoCheckFields(bool testConds,bool runActions) {",
                *(["    int p;", "    int mask;"] if ui.shared else (["    int mask;"] if scripts.static_refs else [])),
                *(["    string k;"] + [f"    int i{i};" for i in range(check_rank)] if checks else []),
                *([f'    if (runActions && UMS_LoadString("MapRevision42")!="" && UMS_LoadString("MapRevision42")!="{revision}") {{',
                   '        DataTableSetString(true,"UMS.Block","Different map revision"); return false;',
                   '    }'] if revision else []),
                f'    if (runActions && UMS_LoadString("Bindings19")!="{schema}") {{',
                '        DataTableSetString(true,"UMS.Block","Incompatible map field layout");',
                "        return false;",
                "    }",
                *(['    if (runActions && !UMSF47_RegionMotion(1)) { DataTableSetString(true,"UMS.Block","Invalid placed region snapshot"); return false; }'] if world.motion else []),
                *(["    if (runActions) {"] + checks + ["    }"] if checks else []),
                "    return true;",
                "}",
            ]
        )
        callbacks.bind(24, "UMS_AutoCheckFields")
    if expanded:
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
