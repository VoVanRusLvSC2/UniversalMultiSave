"""Validate one-shot helper families which may be absent in an early save."""
from collections import Counter

from .dialogs import retirement


def bind_atomic(facts, graph, report, triggers, includes, lines):
    registrations = Counter(name for name, _, _ in facts["registrations"])
    forbidden = set(facts["invalidWrites"]) | set(facts["destroyed"]) | set(includes)
    effects = {name:(count,escapes) for name,count,_,_,escapes in facts["windowEffects"]}
    projected = {row.split("\t")[2] for row in report if row.startswith("GraphControl49\tControl\t")}
    supported = {row.split("\t")[2] for row in report if row.startswith("Supported\tControl\t")}
    for parent, route, children in facts.get("atomicWindows", ()):
        row = f"Partial\tDialog\t{parent}\tExisting window"
        names = {parent, *children}
        if (report.count(row)!=1 or parent not in graph.windows or names & forbidden
                or set(children)!=set(graph.windows[parent]) or not set(children)<=projected & supported
                or any(registrations[name]!=1 for name in names)
                or effects.get(parent)!=(1,[]) or includes.intersection(route)):
            continue
        origins = [v for field,kind,v in facts["widgetOwners"] if field==parent and kind=="Dialog"]
        if len(origins)!=1 or not origins[0].startswith("#"):
            continue
        owners = {parent,origins[0]}
        if (any(v in owners and field not in names for field,_,v in facts["widgetOwners"])
                or any(entry[0] in owners for entry in facts["unboundChildren"])):
            continue
        if not any(triggers.get(handle)==callback and any(r.startswith(
                f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit.")
                for r in report) for callback,handle in zip(route,route[1:])):
            continue
        if not retirement(lines,report,{parent:children},children,includes):
            continue
        graph.atomic_windows[parent] = tuple(children)
        report[report.index(row)] = (f"Supported\tDialog\t{parent}\tAtomic startup family. "
                                     "Explicit absence, ordered stock children and layout checked.")
        report.append(f"AtomicWindow50\tDialog\t{parent}\t{','.join(children)}\t"+"\t".join(route))
