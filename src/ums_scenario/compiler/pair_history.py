"""Preserve repeated scalar and indexed dialog/image allocations in draw order."""

from ..frontend.recovery_ast import index
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..native import core
from ..templates import galaxy
from .image_pairs import PAIR_PENDING


PAIR_VERIFIED = ("Paired image history. Ordered generations, vacancy, identity, layout and "
                 "seat properties checked. Fade interpolation approximate.")


publication = core.pair_publication
render = core.pair_journal


def _sites(handoffs, pairs):
    """Supply Recovery positions in original source coordinates."""
    tree = index(handoffs.source)
    if tree["errors"] or "UMSF50_Publish" in handoffs.source:
        return {}
    getters = [(field, role, start) for field, role, start, *_ in tree["widgets"]["unprovenGetters"]]
    calls = {a: b for a, b, _, fn, arity in tree["calls"] if fn == "DialogLastCreated" and not arity}
    return core.pair_sites(handoffs.source, pairs, getters, calls, set(handoffs.edits))


def bind(pairs, rows, handoffs, graph, builders, report, lines, checks):
    if (not handoffs or handoffs.art or handoffs.families or
            graph.family_history or graph.art_history):
        return
    sizes = {path:int(dims[0][1]) if dims else 1 for path,_,dims in rows if path in pairs}
    # The shared dispatcher emits a branch per concrete slot. Large or
    # dynamic arrays need a different dispatcher, never truncate a family.
    if sizes.keys()!=pairs.keys() or not sizes or min(sizes.values())<1 or sum(sizes.values())>64:
        return
    pending = {f"Partial\t{role}\t{path}\t{PAIR_PENDING}"
               for role, paths in (("Dialog",pairs),("Control",pairs.values())) for path in paths}
    indexes = [i for i,row in enumerate(report) if row in pending]
    if len(indexes)!=len(pending) or {report[i] for i in indexes}!=pending:
        return
    sites = _sites(handoffs, pairs)
    if sites.keys()!=pairs.keys():
        return
    from ..verification.window_art import _fingerprint
    from .dialogs import guarded_recipe
    plans = {path:(child,sizes[path]) for path,child in pairs.items()}
    for path,(child,count) in plans.items():
        axis,start,end = sites[path]
        handoffs.edits[start] = end, publication(path,axis)
        handoffs.families.add(path)
        recipe = guarded_recipe(builders[path],binding_key(path,"Dialog"),True)
        digest = _fingerprint([t.text for t in tokens(recipe)])
        report.append(f"PairHistory50\t{path}\t{child}\t{count}\t{axis or '-'}\t{digest}")
    if not any("bool UMSF49_FixedSurface(" in line for line in lines):
        lines.append(galaxy("FixedWindow49"))
    lines.extend(render(plans))
    graph.family_history=True
    checks.append("    if (!UMSF50_FamilyHistory(1)) { return false; }")
    for i in indexes:
        _, role, path, _ = report[i].split("\t")
        report[i] = f"Supported\t{role}\t{path}\t{PAIR_VERIFIED}"
    return sorted(plans.items())
