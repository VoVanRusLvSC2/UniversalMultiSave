"""Compile resumable call frames and wait continuations."""

from .editor_transaction import apply, snapshot

from .analysis.call_graph import current_effects, DEPENDENCY_WAITS, LIBRARY_WAITS
from .analysis.dependencies import library_helpers
from .compiler.worker import wait_worker
from .native import core
from .analysis.records import pin_fields

# The native trigger still owns its wait. Only parked invocations need a frame.
# Slot zero means an ordinary entry. A generation invalidates obsolete sleepers.
from .compiler.frames import frame_io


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
    shape_inputs=None, scroll_labels=None, screen_callbacks=None, timed=None,
):
    """Replace supported trigger actions only in the generated components copy."""
    from .compiler.entry import event_catalog
    from .analysis.region_readers import DEPENDENCY_FUNCTIONS
    from .compiler.worker import publish_stages
    from .frontend.recovery_ast import _analysis, tree_analysis

    paths = list(local_files or {})
    if local_files is not None:
        local_code = ""  # Rust derives the source from the ordered includes.
    pin_fields(root, code)
    options = dict(
        xml=snapshot(root), code=code, local=local_code,
        includes=[(str(path), local_files[path]) for path in paths],
        helpers=list(library_helpers().items()), dependencies=DEPENDENCY_FUNCTIONS.get(),
        registry=frame_controls, controls=control_locals or {}, shapes=shape_inputs or {},
        waits=LIBRARY_WAITS | DEPENDENCY_WAITS.get(), film=cinema,
        screens=screen_callbacks is not None, closed=worker_triggers is not None,
        claims=(scroll_labels or {}) if wait_control_sites is not None else None,
        regions=list(regions), startup_regions=startup_regions, doodads=list(doodads),
        markers=set(markers), timed=timed or {}, callbacks=[],
        libraries={h: plan.candidate for h, plan in (library_loops or {}).items()},
    )
    (code, runtime, transactions, changed, routes, report, screen,
     control_sites, owners, receipts) = core.expand_handlers(
        tree_analysis(), _analysis(), current_effects(), event_catalog, options,
    )
    # Retain the host's live editor nodes. Rust has already checked these
    # transactions on a private copy and verified the final dispatcher.
    for patches, scripts in transactions:
        apply(root, patches, scripts)
    for index, text in changed:
        local_files[paths[index]] = text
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
        publish_stages(receipts, None, staged_bindings)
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
