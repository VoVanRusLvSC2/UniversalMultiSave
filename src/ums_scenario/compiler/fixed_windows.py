"""Join proven single startup assignments to the live owner and property graph."""
from collections import defaultdict
import re

from ..frontend.recovery_ast import index


def _builder_roots(facts, graph, builders, supported):
    """Match eager children to one parent allocation without replacing its builder."""
    origins = defaultdict(list)
    children = defaultdict(list)
    for field, role, owner in facts["widgetOwners"]:
        if role=="Dialog":
            origins[field].append(owner)
        else:
            children[owner].append(field)
    anonymous = {r[0] for r in facts.get("unboundChildren", ())}
    roster = dict(facts.get("eagerChildren", ()))
    extra = {path for path, _, _, calls, _ in facts["windowEffects"] if calls}
    extra.difference_update(facts.get("closedNamed", ()))
    for path in builders:
        if path not in roster or path in extra:
            continue
        if path in graph.windows or path in graph.private_windows or "[" in path:
            continue
        if len(origins[path])!=1 or not origins[path][0].startswith("#"):
            continue
        cursor=origins[path][0]
        members=children[path]+children[cursor]
        if (sorted(members)!=sorted(roster[path]) or len(members)!=len(set(members)) or not set(members)<=supported
                or {path,cursor} & anonymous or any("[" in c for c in members)):
            continue
        if all(graph.built.get(c, (None,))[1:]==(path,"Child") for c in members):
            yield path, roster[path]


def bind(source, graph, report, triggers, includes, rows=(), lines=None, builders=(), clocks=None):
    from .dialogs import retains_dialog
    tree = index(source)
    facts = tree["widgets"]
    hides = set(facts.get("fixedHides", ()))
    if hides and (includes.intersection({"UMSL47_HideDialog","DialogSetVisible","PlayerGroupAll"})
                  or not retains_dialog(source, tree)):
        hides.clear()
    if (facts.get("all") or facts.get("unknownRetirement") or facts.get("opaqueRetirement")
            or any(method=="DialogDestroy" and field=="?"
                   for field,method,*_ in facts.get("widgetRetirements", ()))):
        return {}
    effects = {name:(count,writes,escapes) for name,count,writes,_,escapes in facts["windowEffects"]}
    sites = defaultdict(list)
    for path, chain, helper, _ in facts.get("fixedWindows", ()):
        sites[path].append((chain,helper))
    supported = {r.split("\t")[2] for r in report if r.startswith("Supported\tControl\t")}
    allowed = {"DialogSetVisible","DialogIsVisible","DialogGetWidth","DialogGetHeight",
               "DialogSetPosition","DialogSetSize","DialogSetEnabled","DialogSetTransparency","DialogGetTransparency"}
    result = {}
    limits = {path:int(dims[0][1]) for path,kind,dims in rows
              if kind=="Dialog" and len(dims)==1 and path.endswith("[i0]") and str(dims[0][1]).isdecimal()}
    # A single constant slot may be published by a startup trigger. Verify
    # every other slot as vacant, including an explicit false bank record.
    indexed = defaultdict(list)
    for name in sites:
        cell = re.fullmatch(r"([a-zA-Z_]\w*(?:\.\w+)*)\[(0|[1-9]\d{0,8})\]",name)
        if cell:
            indexed[cell[1]+"[i0]"].append((name,int(cell[2])))
    eager = dict(_builder_roots(facts, graph, builders, supported))
    from ..verification.projected_roster import candidates
    projections = dict(candidates(facts, graph, builders, supported, report))
    from ..verification.bounded_roster import candidates as bounded_candidates
    bounded = dict(bounded_candidates(facts, graph, builders, supported, report, rows))
    eager.update({p:data[0] for p,data in projections.items()})
    eager.update({p:data[0] for p,data in bounded.items()})
    for path, children in {**graph.windows, **eager}.items():
        name = slot = path
        if "[" in path:
            if len(indexed[path])!=1 or not limits.get(path):
                continue
            slot, cell = indexed[path][0]
            name = path[:-4]+"[]"
            if cell>=limits[path] or any(graph.edges[c].expression!=slot for c in children):
                continue
        if (len(sites[slot])!=1 or not children or not set(children)<=supported
                or name in facts["invalidWrites"] or name in facts["destroyed"]):
            continue
        chain, helper = sites[slot][0]
        trigger = f"Supported\ttrigger\t{chain[1]}\tSingle startup binding {chain[0]}, TriggerAddEventMapInit."
        if (triggers.get(chain[1])!=chain[0] or not any(r.startswith(trigger) for r in report)
                or includes.intersection([path.split(".")[0].split("[")[0],helper,*chain])):
            continue
        count,writes,escapes = effects.get(name, (0,[],[]))
        borrowed = {fn for name,_,helpers in facts.get("fixedBorrows", ()) if name==path for fn in helpers}
        # Recovery emits borrow evidence only if every escape is proven
        # and all helper parameters are consumed by a native constructor.
        if escapes and set(escapes)<=borrowed | {"BinaryExpression"} and borrowed and not includes.intersection(borrowed):
            escapes=[]
        retained = escapes==["UMSL47_HideDialog"] and path in hides
        if count!=1 or (escapes and not retained) or not set(writes)<=allowed:
            continue
        row = f"Partial\tDialog\t{path}\tExisting window"
        if path in eager:
            labels = ("AST isolated UI lifetime, live properties only", "UI-only builder and live controls")
            row = next((f"Partial\tDialog\t{path}\t{label}" for label in labels
                        if f"Partial\tDialog\t{path}\t{label}" in report), None)
        if report.count(row)!=1:
            continue
        if name!=path:
            graph.fixed_cells[path]=(cell,limits[path])
            report.append(f"FixedCell49\tDialog\t{path}\t{cell}\t{limits[path]}")
        if path in eager:
            report.append(f"FixedBuilder50\tDialog\t{path}\t{','.join(children)}")
        if path in bounded:
            report.append("\t".join(("FixedBounded50","Dialog",path,*bounded[path][1:])))
        if path in projections:
            report.append("\t".join(("FixedProjection50","Dialog",path,*projections[path][1:])))
        if retained:
            report.append(f"FixedHide50\tDialog\t{path}")
        result[path] = (chain,helper)
        report[report.index(row)] = (f"Supported\tDialog\t{path}\tFixed startup window. "
            "Constructor, child ownership, mapped visibility, flags and layout checked.")
        report.append("\t".join(("FixedWindow49","Dialog",path,helper,*chain)))
    if lines is not None:
        from .atomic_windows import bind_atomic
        bind_atomic(facts, graph, report, triggers, includes, lines, rows, clocks)
    return result


def check_window_slots(rows, windows, checks, report):
    """Validate each saved constructor once, even for an already live dialog."""
    from ..analysis.ui_graph import OwnerEdge
    from ..templates import galaxy

    from ..verification.bounded_roster import guards
    for record in report:
        if record.startswith("FixedBounded50\t"):
            checks.extend(guards(record, report))
    guard = "\n".join("    "+s for s in galaxy("WindowSlot50").strip().splitlines())
    for path, kind, dims in rows:
        if path not in windows or kind!="Dialog":
            continue
        key = OwnerEdge(path, path, tuple(axis for axis,_ in dims)).bank_key()
        for axis, size in dims:
            checks.append(f"    {axis}=0; while ({axis}<{size}) {{")
        checks.extend((f"    k={key};", guard))
        for axis, _ in reversed(dims):
            checks.append(f"    {axis}+=1; }}")
        sizes = ",".join(str(size) for _,size in dims) or "-"
        report.append(f"WindowSlots50\tDialog\t{path}\t{sizes}")
