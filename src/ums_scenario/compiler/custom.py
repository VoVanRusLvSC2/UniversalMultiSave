"""Compile explicit map-owned TriggerCreate callbacks from editable local files."""

import re
from collections import defaultdict
from pathlib import Path
from textwrap import dedent

from ..analysis.call_graph import functions, wait_calls
from ..parser.lexer import tokens
from ..parser.statements import canonical, parse
from ..source import block, clean
from .frames import MAX_OWNERS


LAZY = Path("@generated-lazy-callbacks")


def lazy_callbacks(code, exported):
    """Recognize private, once-created, eventless async actions from Recovery registrations."""
    from ..frontend.recovery_ast import index
    tree = index(code)
    if tree["errors"]:
        return {}
    mask = clean(code)
    result = {}
    for site in tree["triggers"]:
        callback, handle = site["callback"], site["handle"]
        if not callback or callback not in exported or not handle or not handle.isidentifier():
            continue
        if site["owner"] < 0 or len(site["args"]) != 1:
            continue
        # The only legal uses are declaration, null test, creation and asynchronous dispatch.
        start, end, _ = tree["functions"][site["owner"]]
        caller = mask[start:end]
        h = re.escape(handle)
        if not re.search(r"\bif\s*\(\s*"+h+r"\s*==\s*null\s*\)\s*\{\s*"+h+
                         r"\s*=\s*TriggerCreate\s*\(\s*\)\s*;\s*\}\s*TriggerExecute\s*\(\s*"+h+
                         r"\s*,\s*false\s*,\s*false\s*\)\s*;", caller):
            continue
        if (len(re.findall(r"\b"+h+r"\b", mask)) == 4 and
                re.search(r"\btrigger\s+"+h+r"\s*=\s*null\s*;", mask[:start])):
            result[callback] = handle
    return result


def action_body(fn, unguarded=False):
    """Keep condition-only evaluations outside the resumable action worker."""
    signature = re.fullmatch(
        r"\s*bool\s+(\w+)\s*,\s*bool\s+(\w+)\s*", clean(fn.arguments)
    )
    if fn.kind != "bool" or not signature:
        raise ValueError("unexpected trigger signature")
    cond, run = signature.groups()
    statements = parse(fn.body)
    declarations = []
    initializers = []

    def collect_locals(items, before_guard):
        """Hoist declarations only, keeping each executable initializer at entry."""
        while items:
            match = re.fullmatch(r"(\w+)\s+(\w+)\s*(?:=\s*(.+))?;", items[0].header)
            if not match:
                # A literal or bare scalar loop bound can occupy a typed frame slot. Never
                # move an executable constant initializer across the guard.
                match = re.fullmatch(
                    r"const\s+(int|fixed|bool)\s+(\w+)\s*=\s*([A-Za-z_]\w*|-?\d+(?:\.\d+)?);",
                    items[0].header,
                )
            if not match or match[1] == "return":
                break
            if (
                before_guard
                and match[3]
                and not re.fullmatch(r"(?:[A-Za-z_]\w*|-?\d+(?:\.\d+)?)", match[3])
            ):
                raise ValueError("side effects before the action guard")
            items.pop(0)
            declarations.append(f"{match[1]} {match[2]};")
            if match[3] is not None:
                initializers.append(f"{match[2]} = {match[3]};")

    # Native TriggerExecute(...,false,...) skips the condition on resume.
    # Only move checks already guarded by the condition flag. No initializer
    # or suspended call may cross this boundary.
    checks = []
    while statements and re.sub(r"\s", "", statements[0].header) == f"if({cond})":
        checks.extend(canonical([statements.pop(0)]))
    collect_locals(statements, True)
    if not statements:
        raise ValueError("empty callback")
    if unguarded:
        statements[0:0] = parse(f"if (!{run}) {{ return true; }}")
    guard = statements.pop(0)
    condition = re.sub(r"\s", "", guard.header)
    if (
        condition == f"if({run})"
        and len(statements) == 1
        and statements[0].header == "return true;"
    ):
        statements = list(guard.children) + statements
    elif (
        condition != f"if(!{run})"
        or not guard.children
        or len(guard.children) != 1
        or guard.children[0].header != "return true;"
    ):
        raise ValueError("custom conditions or side effects before the action guard")
    collect_locals(statements, False)
    tail = initializers + list(canonical(statements))
    if not tail or tail[-1] != "return true;":
        raise ValueError("custom return value")
    if re.search(
        r"\b(?:" + cond + "|" + run + r")\b", clean("\n".join(tail))
    ):
        raise ValueError("callback depends on invocation flags or identity")
    body = "\n".join(
        [*declarations, "// Actions", "if (!runActions) { return true; }", *tail]
    )
    return run, body, '\n    '.join(checks)


def prototypes(bindings):
    return "".join(f"bool UMSW_Run{owner}();\n" for owner, _ in bindings)


def bind_local_entries(
    files, entries, helpers, workers, first, source, cinema, flatten, compile_worker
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
    patches = defaultdict(list)
    result = {}
    reports = []
    mask = clean(source)
    for name, handles in targets.items():
        if not all(handles) or not definitions.get(name):
            continue
        path, fn = definitions[name]
        try:
            if first + len(handles) - 1 > MAX_OWNERS:
                raise ValueError("no worker IDs left")
            for handle in handles:
                if path == LAZY:
                    continue
                if len(re.findall(r"\b" + handle + r"\s*=(?!=)", mask)) != 1:
                    raise ValueError("trigger handle can be replaced")
                if not re.search(
                    r"\btrigger\s+" + handle + r"\s*;", clean(files[path][: fn.start])
                ):
                    raise ValueError("handle must be declared before its callback")
            # A prototype is not a direct call. Keep rejecting actual non-event callers.
            without_prototypes = re.sub(
                r"\bbool\s+" + name + r"\s*\(\s*bool\s+\w+\s*,\s*bool\s+\w+\s*\)\s*;",
                "", mask,
            )
            if len(re.findall(r"\b" + name + r"\s*\(", without_prototypes)) != 1:
                raise ValueError("callback also has direct callers")
            run, body, checks = action_body(fn, path == LAZY)
            if any(wait_calls(checks)) or set(re.findall(r"\b(\w+)\s*\(", clean(checks))) & helpers.keys():
                raise ValueError("condition itself can suspend")
            if set(re.findall(r"\b(\w+)\s*\(", clean(body))) & helpers.keys():
                body, _ = flatten(body, helpers)
            pending = {}
            for owner, handle in enumerate(handles, first):
                worker, count, fields = compile_worker(handle, body, owner, source, cinema)
                if len(worker.encode("utf8")) > 256 * 1024:
                    raise ValueError("callback worker exceeds 256 KiB")
                pending[owner] = (handle, worker, count, fields)
        except (ValueError, RecursionError) as exc:
            reports.append(f"CustomRisk\t{fn.line}\t{path.as_posix()} {name} ({exc})")
            continue
        workers.update(pending)
        bindings = list(enumerate(handles, first))
        result[name] = bindings
        dispatch = []
        if checks:
            dispatch.append(checks)
        dispatch.append(f"if (!{run}) {{ return true; }}")
        for owner, handle in bindings:
            call = f"return UMSW_Run{owner}();"
            if len(handles) > 1:
                call = f"if (TriggerGetCurrent()=={handle}) {{ {call} }}"
            dispatch.append(call)
        if len(handles) > 1:
            dispatch.append("return false;")
        patches[path].extend([
            (fn.start, fn.start, prototypes(bindings)),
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
            changes.append((original.start, original.start, prototypes(converted[fn.name])))
            changes.append((original.body_start, original.body_end, fn.body))
    for start, end, patch in sorted(changes, reverse=True):
        code = code[:start] + patch + code[end:]
    return code


def action_locals(actions):
    """Hoist GUI inline declarations to worker scope, retaining assignment order."""
    declarations = []
    output = []
    depth = 0
    for line in actions.splitlines():
        if line == "}":
            depth -= 1
        match = re.fullmatch(r"(\w+)(?:\[(\d+)\])?\s+(\w+)\s*(?:=\s*(.+))?;", line)
        if match and match[1] != "return":
            typ, size, name, value = match.groups()
            if depth or (size and value is not None):
                raise ValueError(f"unsupported scoped local {name}")
            dimension = "[" + size + "]" if size else ""
            declarations.append(f"{typ}{dimension} {name};")
            if value is not None:
                output.append(f"{name} = {value};")
        else:
            output.append(line)
        if line.endswith("{"):
            depth += 1
    return declarations, "\n".join(output)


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

def install_lazy(install, mirrors, custom):
    lines = list(install)
    for name in mirrors.get(LAZY, (None, {}))[1]:
        for _, handle in custom.get(name, ()):
            lines.append(f'    if ({handle}==null) {{ {handle}=TriggerCreate("{name}"); }}')
    return lines
