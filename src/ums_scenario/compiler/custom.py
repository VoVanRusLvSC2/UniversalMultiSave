"""Compile explicit map-owned TriggerCreate callbacks from editable local files."""

import re
from collections import defaultdict
from pathlib import Path
from textwrap import dedent

from ..analysis.call_graph import functions, wait_calls
from ..parser.lexer import tokens
from ..native import core
from ..source import block, clean
from .frames import MAX_OWNERS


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
    files, entries, helpers, workers, first, source, cinema, flatten, compile_worker, control_locals=None, live_controls=None
):
    """Assign a separate resumable worker to each stable registration of a callback."""
    if not files or not entries:
        return {}, []
    targets = defaultdict(list)
    for handle, name, line in entries:
        targets[name].append(handle)
    definitions = {}
    for path, text in files.items():
        for fn in functions(text):
            if fn.name in targets:
                definitions[fn.name] = (
                    (path, fn) if fn.name not in definitions else None
                )
    from ..frontend.recovery_ast import index
    preambles = {}
    for path, text in files.items():
        tree = index(text)
        if tree["errors"]:
            continue
        for start, cond, guard, end, owner in tree["preambles"]:
            preambles[path, tree["functions"][owner][2]] = (start, cond, guard, end)
    project = index(source)
    constants = {key:int(value) for key,value in project["intConstants"]
                 if value.isdecimal() and len(value)<=9} if not project["errors"] else {}
    lazy = lazy_callbacks(source, targets)
    patches = defaultdict(list)
    result = {}
    reports = []
    mask = clean(source)
    # Compute once for the whole project, including local libraries.
    from collections import Counter
    writes = Counter(re.findall(r"\b(\w+)\s*=(?!=)", mask))
    direct = Counter(re.findall(r"\b(\w+)\s*\(", re.sub(
        r"\bbool\s+\w+\s*\(\s*bool\s+\w+\s*,\s*bool\s+\w+\s*\)\s*;", "", mask)))
    declared = {path: {m[1]:m.start() for m in re.finditer(r"\btrigger\s+(\w+)\s*;", clean(text))}
                for path, text in files.items()}
    for name, handles in targets.items():
        if not all(handles) or not definitions.get(name):
            continue
        path, fn = definitions[name]
        try:
            if first + len(handles) - 1 > MAX_OWNERS:
                raise ValueError("no worker IDs left")
            private = len(handles)==1 and lazy.get(name)==handles[0]
            if path == LAZY and not private:
                raise ValueError("private trigger escapes into another file")
            for handle in handles:
                if private:
                    continue
                if writes[handle] != 1:
                    raise ValueError("trigger handle can be replaced")
                if declared[path].get(handle,fn.start) >= fn.start:
                    raise ValueError("handle must be declared before its callback")
            if direct[name] != 1:
                raise ValueError("callback also has direct callers")
            entry = None
            try:
                run, body, checks = action_body(fn, private, constants=constants)
            except ValueError:
                if private:
                    raise
                if (path,name) in preambles:
                    start, cond, guard, end = preambles[path,name]
                    text = files[path]
                    if start+1 != fn.body_start or not end <= fn.body_end:
                        raise ValueError("callback AST span mismatch")
                    run, body, checks = action_body(fn, False, (
                        text[fn.body_start:cond], text[cond:guard], text[end:fn.body_end]), constants)
                else:
                    from .entry import guarded_entry, dispatch_entry
                    body, entry = guarded_entry(fn)
                    checks = entry[1]+"\n"+entry[2]
                    run = entry[4]
            if any(wait_calls(checks)) or set(re.findall(r"\b(\w+)\s*\(", clean(checks))) & helpers.keys():
                raise ValueError("condition itself can suspend")
            if set(re.findall(r"\b(\w+)\s*\(", clean(body))) & helpers.keys():
                body, _ = flatten(body, helpers)
            pending = {}
            control_slots = []
            for owner, handle in enumerate(handles, first):
                typed = (control_locals or {}).get(name)
                opts = {"control_locals": typed, "control_slots": control_slots} if typed else {}
                worker, count, fields = compile_worker(handle, body, owner, source, cinema, **opts)
                if entry:
                    worker = dispatch_entry(worker,owner,entry)
                if len(worker.encode("utf8")) > 256 * 1024:
                    raise ValueError("callback worker exceeds 256 KiB")
                if fields.get("actor"):
                    reports.append(f"EstimatedActor\t{fields['actor']}\t{name} factory only, animation phase unavailable")
                pending[owner] = (handle, worker, count, fields)
        except (ValueError, RecursionError) as exc:
            reports.append(f"CustomRisk\t{fn.line}\t{path.as_posix()} {name} ({exc})")
            continue
        if private:
            reports.append(f"PrivateCallback\t{first}\t{name}")
        for owner, variable, cell in control_slots:
            if live_controls is not None:
                live_controls.setdefault(cell, set()).add(owner)
            reports.append(f"WaitControl48\t{owner}\t{name}\t{variable}\t{cell}")
        workers.update(pending)
        bindings = list(enumerate(handles, first))
        result[name] = bindings
        dispatch = []
        if not entry:
            if checks:
                dispatch.append(checks)
            dispatch.append(f"if (!{run}) {{ return true; }}")
        for owner, handle in bindings:
            call = (f"return UMSW_Enter{owner}({entry[3]},{entry[4]});" if entry
                    else f"return UMSW_Run{owner}();")
            if len(handles) > 1:
                call = f"if (TriggerGetCurrent()=={handle}) {{ {call} }}"
            dispatch.append(call)
        if len(handles) > 1:
            dispatch.append("return false;")
        patches[path].extend([
            (fn.start, fn.start, prototypes(bindings," ".join(dispatch))),
            (fn.body_start, fn.body_end, "\n    " + "\n    ".join(dispatch) + "\n"),
        ])
        reports.append(
            f"CustomWait\t{count}\t{path.as_posix()}:{fn.line} {name} via {', '.join(handles)}"
        )
        first += len(handles)
    for path, edits in patches.items():
        text = files[path]
        for a, b, fragment in sorted(edits, reverse=True):
            text = text[:a] + fragment + text[b:]
        files[path] = text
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
    for start, end, patch in sorted(changes, reverse=True):
        code = code[:start] + patch + code[end:]
    return code


action_locals = core.action_locals


def gate_callbacks(root, code, files, handles):
    """Stop ordinary script event entries during a hold, including non-waiting callbacks."""
    if not handles:
        return code, []
    source = "\n".join([code, *files.values()])
    mask = clean(source)
    events = set(re.findall(r"\bTriggerAddEvent\w+\s*\(\s*(\w+)\s*[,)]", mask))
    hooks = set(re.findall(r"\bUMS\w*\s*\(\s*(\w+)\s*[,)]", mask))
    candidates = []
    for m in re.finditer(r'\b(\w+)\s*=\s*TriggerCreate\s*\(\s*"(\w+)"\s*\)', source):
        handle, callback = m.groups()
        if handle not in handles & events - hooks or not mask.startswith(
            handle, m.start()
        ):
            continue
        if len(re.findall(r"\b" + handle + r"\s*=(?!=)", mask)) != 1:
            continue
        candidates.append((handle, callback, 0))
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
            if re.search(r"\b(?:UMSW_Run\d+|UMSX_Held)\s*\(", clean(fn.body)):
                continue
            if not re.fullmatch(
                r"\s*bool\s+\w+\s*,\s*bool\s+\w+\s*", clean(fn.arguments)
            ):
                continue
            # The original declaration block must remain at the start of the function.
            # Delegate only after checking the hold, so even initializers stay frozen.
            inner = "umsScriptBody_" + fn.name
            if re.search(r"\b" + inner + r"\b", mask):
                raise ValueError(f"Reserved callback name {inner}")
            args = re.findall(r"\bbool\s+(\w+)", clean(fn.arguments))
            wrapper = (
                f"bool {inner}({fn.arguments});\n"
                f"bool {fn.name}({fn.arguments}) {{\n"
                "    if (UMSX_Held()) { return false; }\n"
                f"    return {inner}({','.join(args)});\n"
                "}\n"
                f"bool {inner}({fn.arguments}) {{"
            )
            edits.append((fn.start, fn.body_start, wrapper))
            if path in mirrors:
                original = mirrors[path][1][fn.name]
                changes.append((original.start, original.body_start, wrapper))
            report.append(f"ScriptPauseGuard\t1\t{path.as_posix()} {fn.name}")
        for a, b, fragment in sorted(edits, reverse=True):
            text = text[:a] + fragment + text[b:]
        if path in mirrors:
            if edits:
                mirrors[path][0].text = block(text)
        else:
            files[path] = text
    for a, b, fragment in sorted(changes, reverse=True):
        code = code[:a] + fragment + code[b:]
    return code, report

def install_lazy(install, mirrors, custom, private=()):
    lines = list(install)
    for name in sorted(set(mirrors.get(LAZY, (None, {}))[1]) | set(private)):
        for _, handle in custom.get(name, ()):
            lines.append(f'    if ({handle}==null) {{ {handle}=TriggerCreate("{name}"); }}')
    return lines
