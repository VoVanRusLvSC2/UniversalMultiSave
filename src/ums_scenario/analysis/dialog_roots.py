"""Bound reentrant dialog creation during synchronous library calls."""
import json

# Unit reads from a bank and removals can dispatch gameplay events. These
# leaves require the additional map-init-only proof in umsDialogRoots.
_LEAVES = """
BankKeyCount BankKeyName BankLastCreated BankLastRestoredUnit BankName BankPlayer
BankSectionCount BankSectionName BankValueGetAsFixed BankValueGetAsFlag BankValueGetAsInt
BankValueGetAsPoint BankValueGetAsString BankValueGetAsText BankValueGetAsUnit BankValueIsType
FixedToString IntToString ModI PlayerHandle StringFind StringLength StringSub TextToString
UnitGetPropertyFixed UnitGetType UnitRemove
libNtve_gf_ConvertBooleanToString libNtve_gf_ConvertPointToString
""".split()


class LibraryGraph(dict):
    """Keep the original providers to verify signatures and indirect calls."""
    def __init__(self):
        super().__init__()
        self.providers = {}


def startup_roots(source, providers, requirements):
    from ..frontend.recovery_ast import _query, _parser_input
    if not providers or not requirements:
        return None
    data = _query("umsDialogRoots", _parser_input(source),
                  json.dumps({k:_parser_input(v) for k,v in providers.items()}),
                  json.dumps(sorted(requirements)), json.dumps(_LEAVES))
    return json.loads(data) if data else None


def describe(source, facts, graph, report):
    """Require evidence for every ambiguous creation site, including both branches."""
    from ..source import shape
    calls = dict(facts.get("cursorRequirements", ()))
    providers = getattr(graph, "providers", {})
    if not calls or not providers:
        return
    candidates = {}
    for row in report:
        if not row.startswith("CursorGuard49\t"):
            continue
        _, _, child, parent = row.split("\t")
        sites = [i for i,(name,kind,owner) in enumerate(facts["widgetOwners"])
                 if name == shape(child) and kind == "Control" and owner == "?"]
        if sites and all(calls.get(i) for i in sites):
            candidates[child] = (parent, sorted({x for i in sites for x in calls[i]}))
    required = {x for _,deps in candidates.values() for x in deps}
    roots = startup_roots(source, providers, required)
    if not roots:
        return
    report.append("DialogRoots49\t"+json.dumps(roots, separators=(",",":")))
    for child,(parent,deps) in sorted(candidates.items()):
        report.append(f"CursorStartup49\tControl\t{child}\t{parent}\t{','.join(deps)}")


def linked_tree(source, graph, outside, report):
    """Project external cursor facts onto this map only, never the cached tree."""
    from ..frontend.recovery_ast import index, _vm, _ranges, _parser_input, _query, _signatures
    providers = getattr(graph, "providers", {})
    if not providers:
        return None
    original = index(source)
    facts = original.get("widgets", {})
    unresolved = {failure.get("operation") for _, failure in facts.get("cursorFailures", ())}
    if not any(graph.get(name) for name in unresolved):
        return None

    text = _parser_input(source)
    core = json.loads(_signatures())["core"]
    arities = [[name, len(core[name])-1] for name in _LEAVES if core.get(name)]
    raw = _query("umsDialogRoots", text,
                 json.dumps({k:_parser_input(v) for k,v in providers.items()}),
                 "[]", json.dumps(_LEAVES), json.dumps(arities))
    if not raw:
        return None
    roots = json.loads(raw)
    contracts = [(name, spec) for name, spec in roots.pop("contracts")
                 if graph.get(name) and not set(spec[1]).intersection(outside)]
    if not unresolved.intersection(name for name, _ in contracts):
        return None
    # Provider-dependent analysis has its own cache key. Reuse no positional
    # information if the second pass changed even one publication or owner.
    tree = _ranges(text, json.loads(_vm().get("umsTree")(text, False, json.dumps(contracts))))
    fields = tree.get("widgets", {})
    if tree.get("errors") or any(fields.get(k)!=facts.get(k) for k in ("widgetOwners","registrations")):
        return None
    used = {name for _, symbols in fields.get("flowControls", ()) for name in symbols}
    paths = [[name,graph[name][0],arity] for name,(arity,_) in contracts if name in used]
    if not paths:
        return None
    report.append("CursorImports50\t"+json.dumps(dict(roots,imports=paths),separators=(",",":")))
    return tree
