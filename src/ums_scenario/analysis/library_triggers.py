"""Prove callback lifetimes across the map and its local mod dependencies."""

import json
from pathlib import PurePosixPath
import xml.etree.ElementTree as ET

from ..frontend.recovery_ast import permanent_triggers, _worker_parser, _parser_input
from ..parser.lexer import tokens
from .external_state import read_member


def dependency_archives(roots, direct):
    """Only follow file references under configured mod roots."""
    seen = set()
    queue = list(direct)
    while queue:
        mod = queue.pop()
        if mod in seen:
            continue
        if len(seen) >= 128:
            raise ValueError("Too many library dependencies")
        seen.add(mod)
        yield mod
        doc = read_member(mod, "DocumentInfo")
        if not doc:
            continue
        for item in ET.fromstring(doc).findall(".//Dependencies/Value"):
            path = PurePosixPath((item.text or "").replace("\\", "/").split("file:")[-1])
            if (not path.parts or path.parts[0].lower() != "mods" or ":" in str(path)
                    or ".." in path.parts or path.suffix.lower() != ".sc2mod"):
                continue
            for root in roots:
                target = root.joinpath(*path.parts)
                if target.exists() and target.resolve().is_relative_to(root.resolve()):
                    queue.append(target)
                    break


def includes(code):
    stream = iter(tokens(code))
    for token in stream:
        if token.text != "include":
            continue
        filename = next(stream, None)
        if not filename or filename.kind != "string":
            raise ValueError("Unknown include expression")
        path = PurePosixPath(filename.text[1:-1].replace("\\", "/"))
        if path.is_absolute() or ":" in str(path) or ".." in path.parts or not path.parts:
            raise ValueError("Unsafe include path")
        if str(path).lower().removesuffix(".galaxy") not in {
                "triggerlibs/nativelib", "triggerlibs/natives", "triggerlibs/ai",
                "triggerlibs/swarmcampaignlib", "triggerlibs/libertycampaignlib",
                "triggerlibs/voidcampaignlib"}:
            yield str(path) + ("" if path.suffix.lower() == ".galaxy" else ".galaxy")


def library_sources(code, archives):
    """Do not guess mod precedence for two different definitions of a file."""
    queue = list(includes(code))
    files = {}
    size = 0
    while queue:
        path = queue.pop()
        if path.casefold() in files:
            continue
        if len(files) >= 256:
            raise ValueError("Too many included scripts")
        key = path.replace("/", "\\")
        matches = {body for mod in archives for member in ("Base.SC2Data\\" + key, key)
                   if (body := read_member(mod, member))}
        if len(matches) != 1:
            raise ValueError("Missing or ambiguous library " + path)
        body, = matches
        size += len(body)
        if size > 16_777_216:
            raise ValueError("Library closure exceeds analysis limit")
        files[path.casefold()] = body
        queue.extend(includes(body))
    return files


def suspension_paths(files, callbacks):
    """Shortest static path to a suspension, including helpers in sibling includes."""
    from collections import defaultdict, deque
    from .call_graph import functions
    from ..frontend.recovery_ast import index

    parents = defaultdict(list)
    paths = {}
    seen = set()
    for path, body in files.items():
        parsed = index(body)
        if parsed["errors"]:
            raise ValueError(f"Incomplete library AST in {path}")
        for fn in functions(body):
            if fn.name in seen:
                raise ValueError(f"Duplicate library function {fn.name}")
            seen.add(fn.name)
            if fn.waits:
                callee, line = fn.waits[0]
                paths[fn.name] = f"{path}:{line} {fn.name} -> {callee}"
            for callee, line in fn.calls:
                parents[callee].append((fn.name, path, line))
    queue = deque(paths)
    while queue:
        child = queue.popleft()
        for parent, path, line in parents[child]:
            if parent not in paths:
                paths[parent] = f"{path}:{line} {parent} -> " + paths[child]
                queue.append(parent)
    return {key: paths[callback] for key, callback in callbacks.items() if callback in paths}


def prove_bindings(code, roots, mods, imported, aliases, warnings, session_modes=None, waits=None, loops=None):
    """Only extend the permanent registry for already bound library fields."""
    if not imported:
        return {}
    files = library_sources(code, tuple(dependency_archives(roots, mods)))
    library = "\n".join(files.values())
    # Native counter reads in a dependency bypass map instrumentation.
    if any(t.text in {"TriggerGetExecCount", "TriggerGetEvalCount"} for t in tokens(library)):
        raise ValueError("Library reads uninstrumented trigger counters")
    risks = suspension_paths(files, imported)
    for key, reason in sorted(risks.items()):
        warnings.append(f"LibraryWait\ttrigger\t{key}\t{reason}")
    if waits is not None:
        waits.update(risks)
    gates = {} if session_modes is not None else None
    proven = permanent_triggers(library + "\n" + code, library_startup=True, session_modes=gates)
    vm, _ = _worker_parser()
    closure = _parser_input(library + "\n" + code)
    found = json.loads(vm.get("umsStaticReferences")(closure, json.dumps(sorted(aliases))) or "{}")
    targets = {v for k, group in aliases.items() if set(found.get(k) or []) == set(group)
               for v in group if isinstance(v, str)}
    result = {}
    from ..frontend.recovery_ast import index
    map_handles = {name for name, kind, dims, _ in index(code).get("state", {}).get("globals", ())
                   if kind == "trigger" and not dims}
    for key, (callback, events) in proven.items():
        if key in risks and waits is None:
            continue
        if gates and key in gates:
            if key in targets or key in imported or key not in map_handles:
                continue
            session_modes[key] = gates[key]
        elif imported.get(key) != callback and key not in targets:
            continue
        # A periodic tick needs a separate clock binding in the map.
        if any(event in ("TriggerAddEventTimeElapsed", "TriggerAddEventTimePeriodic") for event in events):
            continue
        result[key] = [callback, events]
        warnings.append(f"LibraryStartup\ttrigger\t{key}\t{callback} through {len(files)} scripts")
    if loops is not None and risks:
        from .library_loops import candidates
        loops.update(candidates(files, code, result, imported, risks))
    return result
