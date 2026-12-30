"""Compile explicit map-owned TriggerCreate callbacks from editable local files."""

from pathlib import Path
from textwrap import dedent

from ..analysis.call_graph import current_effects, functions
from ..parser.lexer import tokens
from ..native import core
from ..source import block


LAZY = Path("@generated-lazy-callbacks")


def lazy_callbacks(code, exported):
    """Recognize private, once-created, eventless async actions from Recovery registrations."""
    from ..frontend.recovery_ast import tree_analysis
    return core.private_callbacks(tree_analysis(), code, set(exported))


def action_body(fn, unguarded=False, preamble=None, constants=None):
    """Keep condition-only evaluations outside the resumable action worker."""
    return core.callback_actions(
        fn.kind, fn.arguments, fn.body, unguarded, constants or {}, preamble,
    )


def prototypes(bindings, dispatch=""):
    return core.callback_prototypes([owner for owner, _ in bindings], dispatch)


def bind_local_entries(
    files, entries, helpers, workers, first, source, cinema, *, recursive=None,
    options=None, evidence=None, control_locals=None, live_controls=None, project_bindings=None,
):
    """Compile each local callback once for all of its stable registrations."""
    if not files or not entries:
        return {}, []
    from ..frontend.recovery_ast import _analysis, tree_analysis
    from .entry import event_catalog
    from .lifetimes import timed_models
    from .pending_ui import scope
    from .worker import publish_family

    paths = list(files)
    if project_bindings is None:
        project_bindings = core.CallbackIndex(source)
    if options is None:
        options = dict(floor=first + len(entries), registry=None, shapes={}, markers=set(),
                       timed_markers=set(), timed=timed_models(), allow_doodads=True)
    if evidence is None:
        evidence = dict(staging={}, staged_bindings=None, overlays={}, inferred_slots=None,
                        screen_plans=None, allow_doodads=True)
    pairs, compiled, updates, notes = core.compile_local(
        tree_analysis(), _analysis(), current_effects(), helpers, event_catalog, scope(source),
        project_bindings, dict(options, film=cinema, screens=False, first=first,
            files=[(files[path], path == LAZY) for path in paths],
            paths=[path.as_posix() for path in paths], entries=entries, controls=control_locals or {}),
    )
    publish_family(compiled, workers, recursive if recursive is not None else {}, evidence, live_controls)
    files.update({paths[i]: text for i, text in updates})
    return dict(pairs), notes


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
