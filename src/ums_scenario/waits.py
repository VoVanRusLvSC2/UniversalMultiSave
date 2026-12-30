"""Compile resumable call frames and wait continuations."""

from .editor_transaction import apply, snapshot

from .analysis.call_graph import current_effects, custom_entries, functions
from .analysis.dependencies import library_helpers
from .compiler.worker import wait_worker
from .native import core
from .compiler.parked import dimensions
from .analysis.records import pin_fields

# The native trigger still owns its wait. Only parked invocations need a frame.
# Slot zero means an ordinary entry. A generation invalidates obsolete sleepers.
from .compiler.custom import (
    bind_local_entries,
    editable_callbacks,
    sync_callbacks,
)
from .compiler.dynamic import instrument_dynamic
from .compiler.custom import install_lazy
from .compiler.frames import MAX_OWNERS, frame_io
from .source import gui_order


def helper_graph(code, local_code=""):
    """Find map helpers that may suspend, including callers without a direct Wait."""
    from .analysis.region_readers import DEPENDENCY_FUNCTIONS
    from .frontend.recovery_ast import _analysis, tree_analysis
    return current_effects().helper_graph(
        _analysis(), tree_analysis(), (code, local_code),
        lambda: dimensions(code + "\n" + local_code),
        list(library_helpers().items()), DEPENDENCY_FUNCTIONS.get(),
    )


# RecursiveEntries allocates synthetic trigger IDs only on a deferred edge.
MAX_EXPANDED_BYTES = core.MAX_EXPANDED_BYTES
flatten_calls = core.flatten_calls


def guard_waits(root, node, body):
    """Apply a single guard using the same ownership checks as a full build."""
    index = [item for item in root if isinstance(item.tag, str)].index(node)
    source, count, edits = core.guard_handler(snapshot(root), index, body)
    apply(root, edits)
    return source, count


def editor_entries(root, code, next_owner, helpers, shape_inputs):
    """Project the GUI once. Only apply XML edits after all workers are compiled."""
    from .frontend.recovery_ast import _analysis
    from .compiler.entry import event_catalog
    from .compiler.lifetimes import timed_models


    code, edits, workers = core.compile_extras(
        _analysis(), current_effects(), event_catalog, helpers, code, next_owner,
        dict(xml=snapshot(root), shapes=shape_inputs or {}, timed=timed_models()),
    )
    apply(root, edits)
    return code, workers


def extra_entries(workers, entries, report):
    """Only delayed startup handlers also execute during installation."""
    install, callbacks = [], []
    for owner, name, worker, n, counts, *args in entries:
        setup, callback, notes = core.extra_entry(owner, name, args[0] if args else None, n, worker)
        workers[owner] = (f"uwMap[{owner}]", worker, n, dict(counts))
        install.extend(setup)
        callbacks.append(callback)
        report.extend(notes)
    return install, callbacks


def expand_waits(
    root, code, cinema=False,
    local_code="", local_files=None, regions=(),
    doodads=(), worker_triggers=None, startup_regions=(),
    markers=(), staged_bindings=None, library_loops=None,
    control_locals=None, frame_controls=None, wait_control_sites=None,
    shape_inputs=None, scroll_labels=None, screen_callbacks=None,
):
    """Replace supported trigger actions only in the generated components copy."""
    from .analysis.frame_controls import FrameBindings
    from .analysis.globals import StagedBindings
    from .compiler.entry import event_catalog
    from .compiler.lifetimes import timed_models
    from .compiler.pending_ui import scope
    from .compiler.worker import publish_batch
    from .frontend.recovery_ast import _analysis, tree_analysis

    overlays = {}
    staging = {}
    trial_bindings = StagedBindings() if staged_bindings is not None else None
    inferred_slots = FrameBindings()
    timed_markers = set()
    screens = {}

    def bound_worker(*args, **kwargs):
        return wait_worker(
            *args, readers=helpers.region_readers, shape_inputs=shape_inputs,
            markers=markers, timed_markers=timed_markers, staging=staging,
            overlays=overlays, staged_bindings=trial_bindings, frame_controls=frame_controls,
            inferred_slots=inferred_slots, allow_doodads=bool(doodads), **kwargs,
        )

    if local_files is not None:
        local_code = "\n".join(local_files.values())
    pin_fields(root, code)
    order = gui_order(root)
    names = core.trigger_names(code)
    if len(names) != len(order) or len(names) != len(set(names)):
        raise ValueError(
            "GUI order differs from generated trigger declarations. Re-export a clean map."
        )
    if len(names) > MAX_OWNERS:
        raise ValueError(f"Expanded supports {MAX_OWNERS} map triggers.")
    helpers = helper_graph(code, local_code)
    code, extra = editor_entries(root, code, len(names) + 1, helpers, shape_inputs)
    workers = {}
    source = code + "\n" + local_code
    if markers:
        markers=tuple(field for field in markers if field not in local_code)
        if any(f.name in {"PingSetPosition","PingLastCreated","libNtve_gf_CreatePingFacingAngle"}
               for f in functions(source)):
            markers=()
        if markers and "PingSetPosition" in code and not any(
                n in source for n in ("UMSP50_", "umsp50", "UMSM50_", "umsm50", "uwMarkerSerial", "uwMarkerRef")):
            from .rewind import persistent_arrays
            persistent_arrays(code,scalar=True,strict="readback",finite=timed_markers)
    entries = list(custom_entries(source, helpers))
    writable, mirrors = editable_callbacks(root, code, local_files, entries)
    from .compiler.recursive import RecursiveEntries

    recursion = RecursiveEntries(
        len(names) + len(extra) + len(entries) + 1,
        source,
        cinema,
        bound_worker,
    )
    live_controls = {}
    project_bindings = core.CallbackIndex(source) if entries else None
    custom, report = bind_local_entries(
        writable,
        entries,
        helpers,
        workers,
        len(names) + len(extra) + 1,
        source,
        cinema,
        recursion,
        bound_worker,
        control_locals=control_locals, live_controls=live_controls, project_bindings=project_bindings,
    )
    routes, unsafe, unstable, notes, private = core.frame_routes(
        tree_analysis(), source, project_bindings, entries, custom,
        {owner: w[0] for owner, w in workers.items()}, worker_triggers is not None,
    )
    if worker_triggers is not None:
        worker_triggers.update(routes)
    report.extend(notes)
    code = sync_callbacks(code, local_files, writable, mirrors, custom)
    code, observed = instrument_dynamic(root, code, local_files, unstable, report)
    if observed:
        helpers = helper_graph(code, "\n".join((local_files or {}).values()))
    effects = current_effects()
    identifiers = {"gt_" + (node.findtext("Identifier") or "") for node in order}

    code, edits, compiled, blocked, guarded, skipped, notes = core.compile_editor(
        tree_analysis(), _analysis(), effects, helpers, event_catalog, scope(code), scope(source),
        dict(names=names, identifiers=identifiers, film=cinema, local=local_code,
             includes=list((local_files or {}).values()), document=lambda: snapshot(root),
             recursive=[(name, row[0]) for name, row in recursion.entries.items()],
             floor=recursion.floor, registry=frame_controls, shapes=shape_inputs or {},
             markers=set(markers), timed_markers=timed_markers, timed=timed_models(),
             screens=screen_callbacks is not None, allow_doodads=bool(doodads)),
    )
    published = publish_batch(
        compiled, staging=staging, staged_bindings=trial_bindings, overlays=overlays,
        inferred_slots=inferred_slots, screen_plans=screens, allow_doodads=bool(doodads),
    )
    apply(root, edits)
    for owner, name, prefix, worker, count, widths in published:
        if prefix is None:
            workers[owner] = (name, worker, count, widths)
        else:
            recursion.entries[name] = (owner, name, prefix + worker, count, widths, "")
    unsafe.extend(blocked)
    report.extend(notes)
    install, callbacks = extra_entries(
        workers, extra + list(recursion.entries.values()), report
    )
    declarations = []
    if library_loops:
        from .compiler.library_loops import lower
        declarations, startups, library_callbacks = lower(
            workers, code, source, len(names)+1, library_loops, wait_worker, report)
        install.extend(startups)
        callbacks.extend(library_callbacks)
    if not workers and not guarded and not unsafe and not observed:
        return code, "", "\n".join(report) + "\n"
    refresh = [pair for group in custom.values() for pair in group]
    scroll_checks, control_sites, notes = core.frame_evidence(
        [(owner, name, widths) for owner, (name, _, _, widths) in workers.items()],
        set(names), dict(inferred_slots), inferred_slots.steps, len(regions),
        (scroll_labels or {}) if wait_control_sites is not None else None,
    )
    report.extend(notes)
    independent_clock = core.independent_clock(code, local_code)
    from .compiler.overlay import prepare_ui
    overlays, screen = prepare_ui(workers, overlays, screens, report)
    runtime = frame_io(
        workers, skipped, unsafe, install_lazy(install, mirrors, custom, private),
        refresh, observed, regions, independent_clock, doodads, startup_regions,
        staging, live_controls, overlays, window_report=report,
        scroll_checks=scroll_checks, screen=screen[1] if screen else None,
    )
    # Delay UI evidence until the final dispatch table has been checked.
    runtime = core.finish_frames(declarations, runtime, bool(guarded), callbacks)
    if screen:
        screen_callbacks.add(screen[0])
    if wait_control_sites is not None:
        for field, handlers in control_sites.items():
            wait_control_sites.setdefault(field, []).extend(handlers)
    if trial_bindings is not None:
        trial_bindings.publish(staged_bindings, workers)
    return code, runtime, "\n".join(report) + "\n"


def prune_actions(root):
    """Only detach nodes unreachable from every permanent editor definition."""
    roots = root.findall("Root")
    if not roots:
        return 0

    def edges(node):
        return [(e.get("Library", ""), e.get("Type"), e.get("Id", ""))
                for e in node.iter() if e is not node and e.get("Type")]

    nodes = root.findall("Element")
    stale = core.detached_actions(
        root.get("Id", ""), [edge for tree in roots for edge in edges(tree)],
        [((e.get("Type", ""), e.get("Id", "")), edges(e)) for e in nodes],
    )
    if stale:
        removed = {nodes[i] for i in stale}
        root[:] = [e for e in root if e not in removed]
    return len(stale)
