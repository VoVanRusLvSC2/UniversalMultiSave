"""Bound reentrant dialog creation during synchronous library calls."""
import json

from ..native import core
from ..frontend.recovery_ast import _analysis


class LibraryGraph(dict):
    """Keep the original providers to verify signatures and indirect calls."""
    def __init__(self):
        super().__init__()
        self.providers = {}


def startup_roots(source, providers, requirements):
    if not providers or not requirements:
        return None
    raw = core.startup_roots(_analysis(), source, list(providers.items()), set(requirements))
    return json.loads(raw) if raw else None


def describe(source, proof, graph, report):
    required, candidates = proof
    providers = getattr(graph, "providers", {})
    if not required or not providers:
        return
    raw = core.startup_roots(_analysis(), source, list(providers.items()), required)
    if raw:
        report.append("DialogRoots49\t" + raw)
        report.extend(candidates)


def linked_tree(source, graph, outside, report):
    """Project external cursor facts onto this map only, never the cached tree."""
    from ..frontend.recovery_ast import index, relink_widgets
    providers = getattr(graph, "providers", {})
    if not providers and "UnitInventory" not in source and "UnitGroupIssueOrder" not in source:
        return None
    original = index(source)
    facts = original.get("widgets", {})
    unresolved = {failure.get("operation") for _, failure in facts.get("cursorFailures", ())}
    unresolved.discard(None)
    if not unresolved:
        return None
    links = core.cursor_links(_analysis(), source, list(providers.items()), graph or {},
                              set(outside), unresolved)
    if not links:
        return None
    # Provider-dependent analysis has its own cache key. Reuse no positional
    # information if the second pass changed even one publication or owner.
    tree = relink_widgets(source, original, links)
    if not tree:
        return None
    fields = tree.get("widgets", {})
    if tree.get("errors") or any(fields.get(k)!=facts.get(k) for k in ("widgetOwners","registrations")):
        return None
    used = {name for _, symbols in fields.get("flowControls", ()) for name in symbols}
    note = links.report(used)
    if not note:
        return None
    report.append(note)
    return tree
