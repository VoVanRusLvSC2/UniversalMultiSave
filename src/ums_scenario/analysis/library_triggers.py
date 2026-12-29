"""Prove callback lifetimes across the map and its local mod dependencies."""

import json

from ..frontend.recovery_ast import permanent_triggers, _worker_parser, _parser_input
from ..native import core
from .external_state import read_member


def suspension_paths(files, callbacks):
    """Recovery supplies calls in declaration order. Rust resolves cross-file cycles."""
    from .call_graph import functions
    from ..frontend.recovery_ast import index
    rows = []
    for path, body in files.items():
        if index(body)["errors"]:
            raise ValueError(f"Incomplete library AST in {path}")
        rows.extend((path, fn.name, fn.calls, fn.waits) for fn in functions(body))
    return core.library_risks(rows, callbacks)


def prove_bindings(code, roots, mods, imported, aliases, warnings, session_modes=None, waits=None, loops=None):
    """Only extend the permanent registry for already bound library fields."""
    if not imported:
        return {}
    files = dict(core.library_scripts(code, roots, mods, read_member))
    library = "\n".join(files.values())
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
