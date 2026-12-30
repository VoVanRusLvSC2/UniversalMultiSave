"""Compile resumable call frames and wait continuations."""

from .editor_transaction import apply, snapshot

from .analysis.call_graph import current_effects, DEPENDENCY_WAITS, LIBRARY_WAITS, functions
from .analysis.dependencies import library_helpers
from .compiler.worker import wait_worker
from .native import core
from .analysis.records import pin_fields

# The native trigger still owns its wait. Only parked invocations need a frame.
# Slot zero means an ordinary entry. A generation invalidates obsolete sleepers.
from .source import block
from .compiler.dynamic import instrument_dynamic
from .compiler.frames import emit_frames, frame_io


def helper_graph(code, local_code=""):
    """Find map helpers that may suspend, including callers without a direct Wait."""
    from .analysis.region_readers import DEPENDENCY_FUNCTIONS
    from .frontend.recovery_ast import _analysis, tree_analysis
    return current_effects().helper_graph(
        _analysis(), tree_analysis(), (code, local_code),
        list(library_helpers().items()), DEPENDENCY_FUNCTIONS.get(),
    )


# Synthetic trigger IDs are allocated only on deferred edges.
MAX_EXPANDED_BYTES = core.MAX_EXPANDED_BYTES
flatten_calls = core.flatten_calls


def guard_waits(root, node, body):
    """Apply a single guard using the same ownership checks as a full build."""
    index = [item for item in root if isinstance(item.tag, str)].index(node)
    source, count, edits = core.guard_handler(snapshot(root), index, body)
    apply(root, edits)
    return source, count


def editor_entries(root, code, helpers, shape_inputs):
    """Project the GUI once. Only apply XML edits after all workers are compiled."""
    from .frontend.recovery_ast import _analysis
    from .compiler.entry import event_catalog
    from .compiler.lifetimes import timed_models


    code, edits, workers = core.compile_extras(
        _analysis(), current_effects(), event_catalog, helpers, code,
        dict(xml=snapshot(root), shapes=shape_inputs or {}, timed=timed_models()),
    )
    apply(root, edits)
    return code, workers


def extra_entries(workers, entries, report):
    """Only delayed startup handlers also execute during installation."""
    rows, install, callbacks, notes = core.extra_workers(set(workers), [
        (owner, name, body, steps, list(dict(widths).items()), args[0] if args else None)
        for owner, name, body, steps, widths, *args in entries
    ])
    workers.update({owner: (name, body, steps, dict(widths))
                    for owner, name, body, steps, widths in rows})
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
    from .compiler.entry import event_catalog
    from .compiler.lifetimes import timed_models
    from .compiler.pending_ui import scope
    from .compiler.worker import publish_stages
    from .frontend.recovery_ast import _analysis, tree_analysis

    receipts = []
    bodies = []
    timed_markers = set()

    if local_files is not None:
        local_code = "\n".join(local_files.values())
    pin_fields(root, code)
    helpers = helper_graph(code, local_code)
    code, startup = editor_entries(root, code, helpers, shape_inputs)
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
    paths = list(local_files or {})
    scripts = [(node.get("Id", ""), elem)
               for node in root.findall("Element[@Type='CustomScript']")
               if (elem := node.find("ScriptCode")) is not None and elem.text]
    options = dict(registry=frame_controls, shapes=shape_inputs or {}, startup=startup, film=cinema,
                   markers=set(markers), timed_markers=timed_markers, timed=timed_models(),
                   allow_doodads=bool(doodads))
    # Rust pairs each edit with the original include or ScriptCode ordinal.
    (code, bindings, family, changed, edited, routes, unsafe, unstable,
     report, lazy, floor) = core.local_dispatch(
        tree_analysis(), _analysis(), current_effects(), helpers, event_catalog, scope(source), code,
        dict(options, screens=False, waits=LIBRARY_WAITS | DEPENDENCY_WAITS.get(),
             includes=[(path.as_posix(), local_files[path]) for path in paths],
             scripts=[(uid, elem.text) for uid, elem in scripts],
             controls=control_locals or {}, closed=worker_triggers is not None),
    )
    if family is not None:
        bodies.append(family[0])
        receipts.append(family[1])
    for index, text in changed:
        local_files[paths[index]] = text
    for index, text in edited:
        scripts[index][1].text = block(text)
    code, observed = instrument_dynamic(root, code, local_files, unstable, report)
    if observed:
        helpers = helper_graph(code, "\n".join((local_files or {}).values()))
    effects = current_effects()

    code, edits, compiled, blocked, guarded, skipped, notes = core.compile_editor(
        tree_analysis(), _analysis(), effects, helpers, event_catalog, scope(code), scope(source),
        dict(options, floor=floor, local=local_code,
             includes=list((local_files or {}).values()), document=lambda: snapshot(root),
             recursive=[row for group in bodies for row in group.children()],
             screens=screen_callbacks is not None),
    )
    bodies.append(compiled[0])
    receipts.append(compiled[1])
    apply(root, edits)
    unsafe.extend(blocked)
    report.extend(notes)
    # Keep extra owners, rewrites and the dispatcher in one native transaction.
    runtime, screen, control_sites, owners = emit_frames(
        workers, skipped, unsafe, observed=observed, regions=regions,
        doodads=doodads, startup_regions=startup_regions, window_report=report,
        dispatch=dict(
            code=code, local=local_code, receipts=receipts,
            slots={}, steps={}, screens={}, declarations=[], guarded=bool(guarded), callbacks=[],
            claims=(scroll_labels or {}) if wait_control_sites is not None else None,
            startup=startup, bodies=bodies, effects=effects, catalog=event_catalog, source=scope(source),
            lazy=lazy, bindings=bindings, timed=options["timed"],
            libraries={h: plan.candidate for h, plan in (library_loops or {}).items()},
        ),
    )
    if library_loops:
        accepted = dict(owners)
        for handle, plan in library_loops.items():
            plan.owner = accepted.get(handle, 0)
    if worker_triggers is not None:
        worker_triggers.update(routes)
    if screen:
        screen_callbacks.add(screen)
    if wait_control_sites is not None:
        for field, handlers in control_sites.items():
            wait_control_sites.setdefault(field, []).extend(handlers)
    if staged_bindings is not None:
        for group in receipts:
            publish_stages(group, None, staged_bindings)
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
