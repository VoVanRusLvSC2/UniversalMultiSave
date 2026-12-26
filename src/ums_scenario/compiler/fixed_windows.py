"""Join proven single startup assignments to the live owner and property graph."""
from collections import defaultdict

from ..frontend.recovery_ast import index


def bind(source, graph, report, triggers, includes):
    facts = index(source)["widgets"]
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
               "DialogSetPosition","DialogSetSize","DialogSetEnabled"}
    result = {}
    for path, children in graph.windows.items():
        if ("[" in path or len(sites[path])!=1 or not children or not set(children)<=supported
                or path in facts["invalidWrites"] or path in facts["destroyed"]):
            continue
        chain, helper = sites[path][0]
        trigger = f"Supported\ttrigger\t{chain[1]}\tSingle startup binding {chain[0]}, TriggerAddEventMapInit."
        if (triggers.get(chain[1])!=chain[0] or not any(r.startswith(trigger) for r in report)
                or includes.intersection([path.split(".")[0],helper,*chain])):
            continue
        count,writes,escapes = effects.get(path, (0,[],[]))
        borrowed = {fn for name,_,helpers in facts.get("fixedBorrows", ()) if name==path for fn in helpers}
        # Recovery emits borrow evidence only if every escape is proven
        # and all helper parameters are consumed by a native constructor.
        if escapes and set(escapes)<=borrowed | {"BinaryExpression"} and borrowed and not includes.intersection(borrowed):
            escapes=[]
        if count!=1 or escapes or not set(writes)<=allowed:
            continue
        row = f"Partial\tDialog\t{path}\tExisting window"
        if report.count(row)!=1:
            continue
        result[path] = (chain,helper)
        report[report.index(row)] = (f"Supported\tDialog\t{path}\tFixed startup window. "
            "Constructor, child ownership, mapped visibility, flags and layout checked.")
        report.append("\t".join(("FixedWindow49","Dialog",path,helper,*chain)))
    return result
