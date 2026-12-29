"""Compile explicit map-owned TriggerCreate callbacks from editable local files."""

from collections import defaultdict
from pathlib import Path
from textwrap import dedent

from ..analysis.call_graph import current_effects, functions, syntax
from ..parser.lexer import tokens
from ..native import core
from ..source import block


LAZY = Path("@generated-lazy-callbacks")


def lazy_callbacks(code, exported):
    """Recognize private, once-created, eventless async actions from Recovery registrations."""
    from ..frontend.recovery_ast import index
    tree = index(code)
    if tree["errors"]:
        return {}
    return {name:handle for name,handle in tree["lazy"] if name in exported}


def action_body(fn, unguarded=False, preamble=None, constants=None):
    """Keep condition-only evaluations outside the resumable action worker."""
    return core.callback_actions(
        fn.kind, fn.arguments, fn.body, unguarded, constants or {}, preamble,
    )


def prototypes(bindings, dispatch=""):
    return core.callback_prototypes([owner for owner, _ in bindings], dispatch)


def bind_local_entries(
    files, entries, helpers, workers, first, source, cinema, recursion, compile_worker, control_locals=None, live_controls=None, project_bindings=None
):
    """Assign a separate resumable worker to each stable registration of a callback."""
    if not files or not entries:
        return {}, []
    from ..frontend.recovery_ast import _analysis, index
    from .entry import dispatch_entry

    effects = current_effects()
    paths = list(files)
    sources = []
    for path, text in files.items():
        tree = index(text)
        preambles = [] if tree["errors"] else [tuple(row) for row in tree["preambles"]]
        sources.append((text, syntax(text), preambles, path == LAZY))
    project = index(source)
    constants = {key: int(value) for key, value in project["intConstants"]
                 if value.isdecimal() and len(value) <= 9} if not project["errors"] else {}
    lazy = {} if project["errors"] else dict(project["lazy"])
    callbacks = core.LocalCallbacks(effects, sources, entries, lazy, constants, set(helpers))
    patches = defaultdict(list)
    result = {}
    reports = []
    if project_bindings is None:
        project_bindings = core.CallbackIndex(source)
    analysis = _analysis()
    for i, (name, handles, file, line, private) in enumerate(callbacks.targets()):
        path = paths[file]
        previous = recursion.entries.copy() if recursion else None
        estimates = []
        try:
            body, entry, nested, edits = callbacks.prepare(
                analysis, effects, project_bindings, i, first
            )
            if nested:
                body, _ = recursion.expand(body, helpers)
            pending = {}
            control_slots = []
            for owner, handle in enumerate(handles, first):
                typed = (control_locals or {}).get(name)
                opts = {"control_locals": typed, "control_slots": control_slots} if typed else {}
                worker, count, fields = compile_worker(handle, body, owner, source, cinema, **opts)
                if entry:
                    worker = dispatch_entry(worker,owner,entry)
                if len(worker.encode("utf8")) > core.MAX_WORKER_BYTES:
                    raise ValueError("callback worker exceeds 256 KiB")
                if fields.get("actor"):
                    estimates.append(f"EstimatedActor\t{fields['actor']}\t{name} factory only, animation phase unavailable")
                pending[owner] = (handle, worker, count, fields)
        except (ValueError, RecursionError) as exc:
            if recursion:
                recursion.entries = previous
            reports.append(f"CustomRisk\t{line}\t{path.as_posix()} {name} ({exc})")
            continue
        reports.extend(estimates)
        if private:
            reports.append(f"PrivateCallback\t{first}\t{name}")
        for owner, variable, cell in control_slots:
            if live_controls is not None:
                live_controls.setdefault(cell, set()).add(owner)
            reports.append(f"WaitControl48\t{owner}\t{name}\t{variable}\t{cell}")
        workers.update(pending)
        bindings = list(enumerate(handles, first))
        result[name] = bindings
        patches[path].extend(edits)
        reports.append(
            f"CustomWait\t{count}\t{path.as_posix()}:{line} {name} via {', '.join(handles)}"
        )
        first += len(handles)
    files.update({path: core.callback_patch(files[path], edits) for path, edits in patches.items()})
    return result, reports


def editable_callbacks(root, code, files, entries):
    """Match complete GUI custom definitions to their exported token streams."""
    writable = dict(files or {})
    mirrors = {}
    if not entries:
        return writable, mirrors
    wanted = {name for _, name, _ in entries}
    exported = {fn.name: fn for fn in functions(code) if fn.name in wanted}
    if not exported:
        return writable, mirrors

    def signature(fn):
        return [t.text for t in tokens(fn.arguments + "\n" + fn.body)]

    for node in root.findall("Element[@Type='CustomScript']"):
        elem = node.find("ScriptCode")
        if (
            elem is None
            or not elem.text
            or not any(name in elem.text for name in exported)
        ):
            continue
        path = Path("Triggers") / (node.get("Id", "") + ".galaxy")
        if path in writable:
            continue
        try:
            targets = [fn for fn in functions(elem.text) if fn.name in wanted]
        except ValueError:
            continue  # Fragments spanning multiple XML nodes cannot be edited independently.
        if targets and all(
            fn.name in exported and signature(fn) == signature(exported[fn.name])
            for fn in targets
        ):
            # The editor strips a fixed prefix from every line based on the
            # closing XML indentation. Edit unindented text, then pad all lines
            # together so newly inserted declarations keep their first tokens.
            writable[path] = dedent(elem.text).strip("\r\n")
            mirrors[path] = (elem, {fn.name: exported[fn.name] for fn in targets})
    unique = {n for n in exported if sum(callback == n for _,callback,_ in entries) == 1}
    mirrored = {n for _, group in mirrors.values() for n in group}
    targets = {n:exported[n] for n in lazy_callbacks(code,exported) if n in unique - mirrored}
    if targets:
        writable[LAZY] = "\n".join(code[fn.start:fn.body_end+1] for fn in targets.values())
        mirrors[LAZY] = (None, targets)
    return writable, mirrors


def sync_callbacks(code, files, writable, mirrors, converted):
    """Apply identical worker delegations to editor XML and the runnable export."""
    changes = []
    for path, text in writable.items():
        if path not in mirrors:
            files[path] = text
            continue
        elem, targets = mirrors[path]
        if not converted.keys() & targets.keys():
            continue
        if elem is not None:
            elem.text = block(text)
        for fn in functions(text):
            if fn.name not in converted or fn.name not in targets:
                continue
            original = targets[fn.name]
            changes.append((original.start, original.start, prototypes(converted[fn.name],fn.body)))
            changes.append((original.body_start, original.body_end, fn.body))
    return core.callback_patch(code, changes) if changes else code


action_locals = core.action_locals


def gate_callbacks(root, code, files, handles):
    """Stop ordinary script event entries during a hold, including non-waiting callbacks."""
    if not handles:
        return code, []
    source = "\n".join([code, *files.values()])
    bindings = core.CallbackIndex(source)
    candidates = bindings.candidates(set(handles))
    if not candidates:
        return code, []
    writable, mirrors = editable_callbacks(root, code, files, candidates)
    names = {n for _, n, _ in candidates}
    changes = []
    report = []
    for path, text in writable.items():
        edits = []
        for fn in functions(text):
            if fn.name not in names or fn.kind != "bool":
                continue
            wrapper = bindings.guard(fn.name, fn.arguments, fn.body)
            if wrapper is None:
                continue
            edits.append((fn.start, fn.body_start, wrapper))
            if path in mirrors:
                original = mirrors[path][1][fn.name]
                changes.append((original.start, original.body_start, wrapper))
            report.append(f"ScriptPauseGuard\t1\t{path.as_posix()} {fn.name}")
        if not edits:
            continue
        text = core.callback_patch(text, edits)
        if path in mirrors:
            elem = mirrors[path][0]
            if elem is not None:
                elem.text = block(text)
        else:
            files[path] = text
    return (core.callback_patch(code, changes) if changes else code), report


def install_lazy(install, mirrors, custom, private=()):
    lines = list(install)
    for name in sorted(set(mirrors.get(LAZY, (None, {}))[1]) | set(private)):
        for _, handle in custom.get(name, ()):
            lines.append(f'    if ({handle}==null) {{ {handle}=TriggerCreate("{name}"); }}')
    return lines
