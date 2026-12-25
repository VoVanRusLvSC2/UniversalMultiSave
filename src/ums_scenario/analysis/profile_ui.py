"""Identify UI handlers that can revisit persistent map-owned profile data.

Reachability is evidence for review, not proof of data flow between two
arguments. Keep this read-only: a checkpoint does not own the map's bank.
"""
from bisect import bisect_right
from collections import defaultdict, deque

from ..frontend.recovery_ast import index


_TYPES = ("Fixed", "Flag", "Int", "Point", "String", "Text", "Unit")
_READ = {"BankValueGetAs" + t for t in _TYPES} | {
    "BankSectionExists", "BankKeyExists", "BankKeyCount", "BankSectionCount",
}
_WRITE = {"BankValueSetFrom" + t for t in _TYPES} | {
    "BankKeyRemove", "BankSectionRemove", "BankRemove",
}


def _witnesses(callers, sites):
    """Shortest direct-call witness per owner, including recursive groups."""
    result = dict(sites)
    queue = deque(result)
    while queue:
        child = queue.popleft()
        for parent in callers.get(child, ()):
            if parent not in result:
                result[parent] = parent + " -> " + result[child]
                queue.append(parent)
    return result


def profile_ui_rows(source):
    if "Bank" not in source or "Dialog" not in source:
        return []
    tree = index(source)
    if tree["errors"]:
        return ["ProfileUIAudit\tControl\t-\tIncomplete AST, profile dependencies unknown"]
    lines = [i for i, c in enumerate(source) if c == "\n"]
    functions = [name for _, _, name in tree["functions"]]
    local = set(functions)
    callers = defaultdict(dict)
    reads, writes, controls, events = {}, {}, {}, {}
    for start, _, owner, name, _ in tree["calls"]:
        if not isinstance(owner, int) or not 0 <= owner < len(functions):
            continue
        fn = functions[owner]
        if name in local:
            callers[name][fn] = None
            continue
        if name in _READ:
            sites = reads
        elif name in _WRITE:
            sites = writes
        elif name == "EventDialogControl":
            sites = events
        elif name.startswith(("DialogControlSet", "libNtve_gf_SetDialogItem")):
            sites = controls
        else:
            continue
        line = bisect_right(lines, start) + 1
        sites.setdefault(fn, f"{fn} -> {name} (line {line})")

    read = _witnesses(callers, reads)
    write = _witnesses(callers, writes)
    rows = []
    for fn in sorted((controls.keys() & read.keys()) | (events.keys() & write.keys())):
        paths = [group[fn] for group in (events, controls, read, write) if fn in group]
        rows.append(f"ProfileUIRisk\tControl\t{fn}\tExternal bank contents remain live. "
                    "Possible dependency in source script. " + " | ".join(paths))
    return rows
