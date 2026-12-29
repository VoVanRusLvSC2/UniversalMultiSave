"""Compile resumable call frames and wait continuations."""

import xml.etree.ElementTree as ET

from .analysis.call_graph import current_effects, custom_entries, functions, syntax
from .analysis.dependencies import library_helpers
from .compiler.worker import MAX_WORKER_BYTES, timer_context, wait_worker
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
from .source import block, gui_actions, gui_order, trigger_nodes


def helper_graph(code, local_code=""):
    """Find map helpers that may suspend, including callers without a direct Wait."""
    from .analysis.region_readers import DEPENDENCY_FUNCTIONS
    from .frontend.recovery_ast import _analysis
    return current_effects().helper_graph(
        _analysis(), (code, syntax(code)), (local_code, syntax(local_code)),
        lambda: dimensions(code + "\n" + local_code),
        list(library_helpers().items()), DEPENDENCY_FUNCTIONS.get(),
    )


# RecursiveEntries allocates synthetic trigger IDs only on a deferred edge.
MAX_EXPANDED_BYTES = core.MAX_EXPANDED_BYTES
flatten_calls = core.flatten_calls


def _call_ids(node, owner):
    return [ref.get("Id", "") for ref in node
            if ref.get("Type") == "FunctionCall" and ref.get("Library", "") in ("", owner)]


def _calls(root):
    calls = root.findall("Element[@Type='FunctionCall']")
    owner = root.get("Id", "")
    return calls, core.GuiCalls([
        (e.get("Id", ""), e.find("Disabled") is not None,
         [d.get("Id", "") for d in e.findall("FunctionDef[@Library='Ntve']")],
         _call_ids(e, owner))
        for e in calls
    ])


def _guard_graph(root):
    from collections import Counter
    calls, graph = _calls(root)
    owner = root.get("Id", "")
    uses = Counter(
        ref.get("Id", "") for definition in root.findall("Element")
        for ref in definition.iter() if ref is not definition
        and ref.get("Type") == "FunctionCall" and ref.get("Library", "") in ("", owner)
    )
    shared = {key for key, count in uses.items() if count > 1}
    return calls, graph, shared


def guard_waits(root, node, body, snapshot=None):
    """Apply guards to unshared editor calls only after the script and XML agree."""
    calls, graph, shared = snapshot or _guard_graph(root)
    edits = graph.guarded(_call_ids(node, root.get("Id", "")), shared, body)
    for index, (start, end, statement) in reversed(edits):
        action = calls[index]
        branch = action.find("SubFunctionType")
        action[:] = []
        ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        if branch is not None:
            action.append(branch)
        ET.SubElement(action, "ScriptCode").text = block(statement)
        body = body[:start] + statement + body[end:]
    return body, len(edits)


def _references(elements, owner):
    return [ref.get("Id", "") if ref.get("Library", "") in ("", owner) else ""
            for ref in elements]


def delayed_library_entries(root, code, next_owner, readers=None, shape_inputs=None):
    """Remove the startup registration only when the GUI and script agree."""
    libraries = [
        lib for lib in root.findall("Library")
        if lib.find("Root") is not None and lib.get("Id") != "A55E0401"
    ]
    if not libraries:
        return code, []
    plans = core.library_delays(code, ["lib" + lib.get("Id", "") + "_gt_" for lib in libraries])
    changes, extra = [], []
    for lib, rows in zip(libraries, plans, strict=True):
        nodes = gui_order(lib)
        if len(rows) != len(nodes):
            continue
        _, graph = _calls(lib)
        owner_id = lib.get("Id", "")
        moved = False
        for node, plan in zip(nodes, rows):
            if plan is None or node.find("InitiallyOff") is not None or node.find("Condition") is not None:
                continue
            events, actions = node.findall("Event"), node.findall("Action")
            if not graph.delayed(_references(events, owner_id), _references(actions, owner_id)):
                continue
            owner = next_owner + len(extra)
            if owner > MAX_OWNERS:
                break
            name, start, delay, text = plan
            worker, num, counts = wait_worker(
                f"uwMap[{owner}]", text, owner, readers=readers, shape_inputs=shape_inputs
            )
            changes.extend((start, delay))
            node.remove(events[0])
            node.remove(actions[0])
            moved = True
            extra.append((owner, name, worker, num, counts))
        if moved:
            prune_actions(lib)
    for a, b in sorted(changes, reverse=True):
        code = code[:a] + code[b:]
    return code, extra


def helper_entries(root, code, helpers, next_owner, shape_inputs=None):
    """Replace standalone actions only after compiling their resume handlers."""
    nodes = gui_actions(root)
    if not nodes:
        return code, []
    _, graph = _calls(root)
    shapes = [
        (len(node.findall("Parameter")), graph.direct(_references(node.findall("FunctionCall"), root.get("Id", ""))) if node.find("FlagAction") is not None else 0)
        for node in nodes
    ]
    if not any(waits for _, waits in shapes):
        return code, []
    extra, edits = [], []
    plans = core.standalone_actions(code, shapes, helpers)
    for i, name, start, flat, signature, args, defaults, bounds in plans:
        owner = next_owner + len(extra)
        if owner > MAX_OWNERS:
            break
        try:
            worker, num, counts = wait_worker(
                "TriggerGetCurrent()", flat, owner,
                readers=helpers.region_readers, shape_inputs=shape_inputs,
            )
        except (ValueError, RecursionError):
            continue
        if num != shapes[i][1] or len(worker.encode("utf8")) > MAX_WORKER_BYTES:
            continue
        worker, declaration, invoke = core.bind_action(owner, worker, signature, args)
        uid = f"{0xAB225000 + owner:08X}"
        if root.find(f"Element[@Id='{uid}']") is not None:
            raise ValueError("Helper ID collision")
        node = nodes[i]
        for ref in node.findall("FunctionCall"):
            node.remove(ref)
        ET.SubElement(node, "FunctionCall", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        ET.SubElement(call, "ScriptCode").text = block(invoke)
        edits.extend([(start, start, declaration + "\n"), (*bounds, "\n    " + invoke + "\n")])
        extra.append((owner, name, worker, num, counts, defaults))
    for a, b, text in sorted(edits, reverse=True):
        code = code[:a] + text + code[b:]
    return code, extra


def extra_entries(workers, entries, report):
    """Only delayed startup handlers also execute during installation."""
    install, callbacks = [], []
    for owner, name, worker, n, counts, *args in entries:
        setup, callback, notes = core.extra_entry(owner, name, args[0] if args else None, n, worker)
        workers[owner] = (f"uwMap[{owner}]", worker, n, counts)
        install.extend(setup)
        callbacks.append(callback)
        report.extend(notes)
    return install, callbacks


def editor_preambles(code):
    """Only request Recovery ranges when an editor action label is missing."""
    from .frontend.recovery_ast import index
    tree = index(code)
    if tree["errors"]:
        return []
    return [(tree["functions"][owner][2], start, cond, guard, end)
            for start, cond, guard, end, owner in tree["preambles"]]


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
    from .compiler.screen_wait import eligible_include

    overlays = {}
    staging = {}
    trial_bindings = StagedBindings() if staged_bindings is not None else None
    inferred_slots = FrameBindings()
    timed_markers = set()
    screens = {}

    def bound_worker(*args, **kwargs):
        result = wait_worker(
            *args, readers=helpers.region_readers, shape_inputs=shape_inputs,
            markers=markers, timed_markers=timed_markers, staging=staging,
            overlays=overlays, staged_bindings=trial_bindings, frame_controls=frame_controls,
            inferred_slots=inferred_slots, **kwargs,
        )
        if result[2].get("doodad") and not doodads:
            raise ValueError("unresolved placed doodad")
        return result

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
    nodes = trigger_nodes(names, root)
    helpers = helper_graph(code, local_code)
    code, library = delayed_library_entries(root, code, len(names) + 1, helpers.region_readers, shape_inputs)
    code, standalone = helper_entries(
        root, code, helpers, len(names) + len(library) + 1, shape_inputs
    )
    workers = {}
    specialized = set()
    guarded = 0
    skipped = 0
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
        len(names) + len(library) + len(standalone) + len(entries) + 1,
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
        len(names) + len(library) + len(standalone) + 1,
        source,
        cinema,
        recursion,
        bound_worker,
        control_locals=control_locals, live_controls=live_controls, project_bindings=project_bindings,
    )
    from .compiler.custom import lazy_callbacks
    private = lazy_callbacks(source, custom) if custom else {}
    closed = []
    if worker_triggers is not None and "TriggerCreate" in source:
        from .frontend.recovery_ast import index
        closed = [tuple(row) for row in index(source).get("closedLazy", ())]
    routes, unsafe, unstable, notes = core.frame_routes(
        project_bindings, entries, custom, private,
        {owner: w[0] for owner, w in workers.items()}, closed,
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
    jobs, library_waits = effects.editor_jobs(
        code, names, identifiers, helpers, cinema, lambda: editor_preambles(code)
    )

    def compile_editor(name, body, owner):
        plans = screens if screen_callbacks is not None and eligible_include(local_code, body) else None
        return bound_worker(name, body, owner, code, cinema, screen_plans=plans)

    # Each successful guard changes a private definition. Shared definitions
    # are read-only, so all fallback handlers can use the same graph.
    snapshot = None
    def guard(node, body):
        nonlocal snapshot
        if snapshot is None:
            snapshot = _guard_graph(root)
        return guard_waits(root, node, body, snapshot)

    patches = []
    present = {e.get("Id") for e in root.findall("Element")}
    for job in jobs:
        name, owner = job.name, job.owner
        node = nodes[name]
        previous_entries = recursion.entries.copy()
        try:
            compiled, targets, notes = job.build(
                code, effects, helpers, lambda body: recursion.expand(body, helpers), compile_editor
            )
        except (ValueError, RecursionError) as exc:
            recursion.entries = previous_entries
            count, n, edit, notes = job.fallback(str(exc), lambda body: guard(node, body))
            skipped += count
            unsafe.append(name)
            if edit:
                patches.append(edit)
            guarded += n
            report.extend(notes)
            continue
        worker, num, counts = compiled
        uid, worker, invoke, edit = job.publish(worker)
        if uid in present:
            raise ValueError("Wait action ID collision.")
        for act in node.findall("Action"):
            node.remove(act)
        ET.SubElement(node, "Action", Type="FunctionCall", Id=uid)
        call = ET.SubElement(root, "Element", Type="FunctionCall", Id=uid)
        ET.SubElement(
            call, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
        )
        ET.SubElement(call, "ScriptCode").text = block(invoke)
        patches.append(edit)
        specialized.update(targets)
        workers[owner] = (name, worker, num, counts)
        report.extend(notes)
    # Declaration order defines owners, but patches use source offsets.
    patches.sort(key=lambda patch: patch[0])
    from .analysis.residual import helper_waits
    for status, n, helper, reason in helper_waits(
        code, patches, specialized.union(recursion.entries), (local_files or {}).values()
    ):
        report.append(f"{status}\t{n}\t{helper} ({reason})")
        if status == "NativeWait":
            skipped += n
    if patches:
        code = core.callback_patch(code, patches)
    for handle, n in library_waits:
        unsafe.append(handle)
        skipped += n
        report.append(f"LibraryWait\t{n}\t{handle} (outside map triggers)")
    for target, entry in recursion.entries.items():
        report.append(f"RecursiveEntry\t{entry[0]}\t{target}")
    install, callbacks = extra_entries(
        workers, library + standalone + list(recursion.entries.values()), report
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
    from .compiler.overlay import active_overlays
    overlays = active_overlays(workers, overlays, report)
    from .compiler.screen_wait import finalize
    screen = finalize(screens, workers, screen_callbacks, report)
    runtime = frame_io(
        workers, skipped, unsafe, install_lazy(install, mirrors, custom, private),
        refresh, observed, regions, independent_clock, doodads, startup_regions,
        staging, live_controls, overlays, window_report=report,
        scroll_checks=scroll_checks, screen=screen,
    )
    # Delay UI evidence until the final dispatch table has been checked.
    runtime = core.finish_frames(declarations, runtime, bool(guarded), callbacks)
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
