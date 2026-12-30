"""Compile explicit map-owned TriggerCreate callbacks from editable local files."""

from pathlib import Path
from textwrap import dedent

from ..analysis.call_graph import current_effects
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
    """Keep the editor's XML indentation outside the Galaxy source ranges."""
    from ..frontend.recovery_ast import tree_analysis

    writable = dict(files or {})
    mirrors = {}
    if not entries:
        return writable, mirrors
    nodes = {}
    for node in root.findall("Element[@Type='CustomScript']"):
        elem = node.find("ScriptCode")
        if elem is None or not elem.text:
            continue
        path = Path("Triggers") / (node.get("Id", "") + ".galaxy")
        if path not in writable:
            nodes.setdefault(path, elem)
    paths = list(nodes)
    selected, lazy = core.select_mirrors(
        tree_analysis(), code, [node.text for node in nodes.values()], entries,
    )
    for i, targets in selected:
        path = paths[i]
        elem = nodes[path]
        writable[path] = dedent(elem.text).strip("\r\n")
        mirrors[path] = (elem, targets)
    if lazy:
        writable[LAZY], targets = lazy
        mirrors[LAZY] = (None, targets)
    return writable, mirrors


def sync_callbacks(code, files, writable, mirrors, converted):
    """Validate all runnable edits before publishing any editor or file changes."""
    from ..frontend.recovery_ast import tree_analysis

    active = [(path, elem, targets) for path, (elem, targets) in mirrors.items()
              if converted.keys() & targets.keys()]
    if active:
        code = core.sync_mirrors(tree_analysis(), code,
                                 [(writable[path], targets) for path, _, targets in active], converted)
    for path, elem, _ in active:
        if elem is not None:
            elem.text = block(writable[path])
    for path, text in writable.items():
        if path not in mirrors:
            files[path] = text
    return code


action_locals = core.action_locals


def gate_callbacks(root, code, files, handles):
    """Publish native pause guards to the matching XML nodes or local files."""
    from ..frontend.recovery_ast import tree_analysis

    if not handles:
        return code, []
    bindings = core.CallbackIndex("\n".join([code, *files.values()]))
    candidates = bindings.candidates(set(handles))
    if not candidates:
        return code, []
    writable, mirrors = editable_callbacks(root, code, files, candidates)
    paths = list(writable)
    code, updates, report = core.mirror_guards(
        tree_analysis(), code,
        [(p.as_posix(), writable[p], mirrors[p][1] if p in mirrors else None) for p in paths],
        {name for _, name, _ in candidates}, bindings,
    )
    for i, text in updates:
        path = paths[i]
        if path not in mirrors:
            files[path] = text
        elif (elem := mirrors[path][0]) is not None:
            elem.text = block(text)
    return code, report


def install_lazy(install, mirrors, custom, private=()):
    names = set(mirrors.get(LAZY, (None, {}))[1]) | set(private)
    return core.install_lazy(list(install), names, custom)
