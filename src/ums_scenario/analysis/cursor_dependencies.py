"""Explain unresolved dialog cursor lifetimes using available dependency ASTs.

These paths are diagnostic. Even a function with no calls can mutate globals,
so absence of a witness never grants permission to replay a constructor.
"""
from collections import defaultdict, deque

# Calls that can directly change a UI register or dispatch other scripts.
_BOUNDARIES = {
    "DialogCreate", "DialogDestroy", "DialogDestroyAll", "TriggerExecute",
    "UnitRemove", "UnitKill", "UnitCreate", "Wait", "TriggerWaitForTrigger",
    "BankValueGetAsUnit",
}


def add_library(graph, library, tree):
    edges = defaultdict(set)
    for _, _, owner, name, _ in tree["calls"]:
        edges[owner].add(name)
    for owner, (_, _, name) in enumerate(tree["functions"]):
        graph[name] = None if name in graph else (library, sorted(edges[owner]))


def witness(graph, root):
    """Report a shortest potential dispatch path, even through recursive calls."""
    pending = deque([(root,)])
    visited = {root}
    while pending:
        path = pending.popleft()
        entry = graph.get(path[-1])
        if not entry:
            continue
        for child in entry[1]:
            if child in _BOUNDARIES:
                return " -> ".join((*path, child))
            if child not in visited:
                pending.append((*path, child))
                visited.add(child)
    return ""


def describe(facts, graph, report):
    requirements = defaultdict(set)
    for site, calls in facts.get("cursorRequirements", ()):
        requirements[facts["widgetOwners"][site][0]].update(calls)
    if not requirements:
        return
    from ..source import shape
    guards = [line.split("\t")[2] for line in report if line.startswith("CursorGuard49\t")]
    origins = {}
    for path in guards:
        for call in sorted(requirements[shape(path)]):
            name = call.partition("/")[0]
            if name not in origins:
                entry = graph.get(name)
                label = entry[0] if entry else "ambiguous" if name in graph else "unresolved"
                origins[name] = (label, witness(graph, name) or "No proven cursor contract")
            library, detail = origins[name]
            report.append(f"CursorDependency49\tControl\t{path}\t{call}\t{library}\t{detail}")
