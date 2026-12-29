"""Compile resumable call frames and wait continuations."""

import xml.etree.ElementTree as ET

from .parser.lexer import tokens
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
from .templates import galaxy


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


def guard_waits(root, node, body):
    """Keep the original GUI flow, cancelling a stale invocation at its next direct Wait."""
    steps = []
    calls = {e.get("Id"): e for e in root.findall("Element[@Type='FunctionCall']")}

    def walk(e, depth=0):
        if depth > 64:
            raise ValueError("cyclic GUI calls")
        for ref in e:
            if ref.get("Type") != "FunctionCall" or ref.get("Library"):
                continue
            action = calls.get(ref.get("Id"))
            if action is None or action.find("Disabled") is not None:
                continue
            if action.find("FunctionDef[@Library='Ntve'][@Id='00000242']") is not None:
                steps.append(action)
            else:
                walk(action, depth + 1)

    walk(node)
    if not steps or len({id(e) for e in steps}) != len(steps):
        return body, 0
    edits = core.guarded_waits(body, len(steps))
    if not edits:
        return body, 0
    for action, (start, end, statement) in reversed(list(zip(steps, edits, strict=True))):
        branch = action.find("SubFunctionType")
        action[:] = []
        ET.SubElement(action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123")
        if branch is not None:
            action.append(branch)
        ET.SubElement(action, "ScriptCode").text = block(statement)
        body = body[:start] + statement + body[end:]
    return body, len(steps)


GUARD_RUNTIME = galaxy("WaitGuard")


def _native(call, key):
    return call is not None and call.find(
        f"FunctionDef[@Library='Ntve'][@Id='{key}']"
    ) is not None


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
        calls = {e.get("Id"): e for e in lib.findall("Element[@Type='FunctionCall']")}
        moved = False
        for node, plan in zip(nodes, rows):
            if plan is None or node.find("InitiallyOff") is not None or node.find("Condition") is not None:
                continue
            events, actions = node.findall("Event"), node.findall("Action")
            if len(events) != 1 or len(actions) < 2:
                continue
            if not _native(calls.get(events[0].get("Id")), "00000120"):
                continue
            if not _native(calls.get(actions[0].get("Id")), "00000242"):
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
    calls = {e.get("Id"): e for e in root.findall("Element[@Type='FunctionCall']")}
    shapes = [
        (len(node.findall("Parameter")), sum(
            _native(calls.get(ref.get("Id")), "00000242") for ref in node.findall("FunctionCall")
        ) if node.find("FlagAction") is not None else 0)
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


def expand_waits(root, code, cinema=False, local_code="", local_files=None, regions=(), doodads=(), worker_triggers=None, startup_regions=(), markers=(), staged_bindings=None, library_loops=None, control_locals=None, frame_controls=None, wait_control_sites=None, shape_inputs=None, scroll_labels=None, screen_callbacks=None):
    """Replace supported trigger actions only in the generated components copy."""
    overlays={}
    staging={}
    from .analysis.globals import StagedBindings
    trial_bindings = StagedBindings() if staged_bindings is not None else None
    from .analysis.frame_controls import FrameBindings
    inferred_slots = FrameBindings()
    scroll_checks = []
    timed_markers = set()
    screens = {}
    def bound_worker(*args,**kwargs):
        result=wait_worker(*args, readers=helpers.region_readers, shape_inputs=shape_inputs, markers=markers, timed_markers=timed_markers, staging=staging, overlays=overlays, staged_bindings=trial_bindings, frame_controls=frame_controls, inferred_slots=inferred_slots, **kwargs)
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
    unsafe = []
    skipped = 0
    report = []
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
    if worker_triggers is not None and "TriggerCreate" in source:
        # A closed, eventless callback with no suspension has no worker
        # slot. Its handle still owns logical execution/evaluation counts.
        suspending = {callback for _, callback, _ in entries}
        from .frontend.recovery_ast import index as recovery_index
        for callback, handle in recovery_index(source).get("closedLazy", ()):
            if callback not in suspending:
                worker_triggers[handle]=(callback,None)
                continue
            if callback not in private or len(custom[callback])!=1:
                continue
            owner, bound = custom[callback][0]
            if handle==bound and owner in workers and workers[owner][0]==handle:
                worker_triggers[handle]=(callback,owner)
    code = sync_callbacks(code, local_files, writable, mirrors, custom)
    unstable = set()
    for handle, callback, line in entries:
        if callback in custom:
            continue
        if handle and project_bindings.single_registration(handle, callback):
            unsafe.append(handle)
            report.append(
                f"Blocked\t0\t{callback} while active on {handle} (line {line})"
            )
        else:
            unstable.add(callback)
            report.append(
                f"Unsupported\ttrigger\t{callback}\tNo stable trigger handle at line {line}"
            )
    code, observed = instrument_dynamic(root, code, local_files, unstable, report)
    if observed:
        helpers = helper_graph(code, "\n".join((local_files or {}).values()))
    effects = current_effects()
    identifiers = {"gt_" + (node.findtext("Identifier") or "") for node in order}
    jobs, library_waits = effects.editor_jobs(
        code, names, identifiers, helpers, cinema, lambda: editor_preambles(code)
    )

    def compile_editor(name, body, owner):
        from .compiler.screen_wait import eligible_include
        plans = screens if screen_callbacks is not None and eligible_include(local_code, body) else None
        return bound_worker(name, body, owner, code, cinema, screen_plans=plans)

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
            count, n, edit, notes = job.fallback(str(exc), lambda body: guard_waits(root, node, body))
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
    for owner, (name, _, _, widths) in workers.items():
        # Report only committed workers. A trial compilation may have
        # succeeded before a later check discarded its callback.
        for variable, cell, source_field in inferred_slots.get(owner, ()):
            if wait_control_sites is not None and name in names:
                proof = (scroll_labels or {}).get(source_field)
                if proof:
                    steps = inferred_slots.steps.get(owner, {}).get(source_field)
                    if steps and proof[1:3] == (name+"_Func", variable):
                        scroll_checks.append((owner, cell, source_field, steps))
                        wait_control_sites.setdefault(source_field, []).append(name + "_Func")
                else:
                    wait_control_sites.setdefault(source_field, []).append(name + "_Func")
            report.append(f"WaitControl48\t{owner}\t{name}\t{variable}\t{cell}")
        if widths.get("motion"):
            report.append(f"MotionPanel48\t{owner}\t{name}\tInvocation-local timed panel and constructor inputs")
        for shape in ("localcircle", "localrect"):
            if shape in widths:
                report.append(f"PortableRegion\t{owner}\t{name}\t{widths[shape]} {shape} slots by realized geometry")
        if "region" in widths:
            report.append(f"RegionFrame\t{owner}\t{name}\t{len(regions)} placed IDs, dynamic identities require the original match (4096 distinct regions), shape edits not rewound")
    independent_clock = any("GameSetMissionTimePaused" in src and
                            any(t.text=="GameSetMissionTimePaused" for t in tokens(src))
                            for src in (code,local_code) if src)
    from .compiler.overlay import active_overlays
    overlays = active_overlays(workers, overlays, report)
    from .compiler.screen_wait import finalize
    screen = finalize(screens, workers, screen_callbacks, report)
    runtime = frame_io(workers, skipped, unsafe, install_lazy(install,mirrors,custom,private),
                       refresh, observed, regions, independent_clock,doodads,startup_regions,staging,live_controls,overlays,window_report=report,scroll_checks=scroll_checks,screen=screen)
    if declarations:
        runtime = "\n".join(declarations) + "\n" + runtime
    if guarded:
        runtime += "\n" + GUARD_RUNTIME
    if callbacks:
        runtime += "\n" + "\n".join(callbacks)
    # Validate the emitted worker table before exposing its bindings as UI evidence.
    core.Effects.verify_parking(runtime)
    if trial_bindings is not None:
        trial_bindings.publish(staged_bindings, workers)
    return code, runtime, "\n".join(report) + "\n"


def prune_actions(root):
    """Remove detached action trees that make SC2 mark a clean copy dirty on open."""
    ephemeral = {"FunctionCall", "Param", "Comment"}
    nodes = {(e.get("Type"), e.get("Id")): e for e in root.findall("Element")}
    pending = [root.find("Root")] + [
        n for (kind, _), n in nodes.items() if kind not in ephemeral
    ]
    used = set()
    while pending:
        parent = pending.pop()
        for ref in parent.iter():
            if ref is parent or (
                ref.get("Library") and ref.get("Library") != root.get("Id")
            ):
                continue
            key = (ref.get("Type"), ref.get("Id"))
            if key[0] in ephemeral and key in nodes and key not in used:
                used.add(key)
                pending.append(nodes[key])
    stale = [e for key, e in nodes.items() if key[0] in ephemeral and key not in used]
    if stale:
        removed = set(stale)
        root[:] = [e for e in root if e not in removed]
    return len(stale)
