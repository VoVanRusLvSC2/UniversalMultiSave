"""Validate one-shot helper families which may be absent in an early save."""
from collections import Counter

from ..presentation import binding_key
from ..source import shape
from ..templates import galaxy
from .dialogs import retirement


def _same_grid(parent, children, rows, graph):
    # A constructor may publish into a different axis from the one it reads.
    # Only the identity mapping permits retiring the entire slot together.
    sizes = {path: int(dims[0][1]) for path, kind, dims in rows
             if len(dims)==1 and dims[0][0]=="i0" and str(dims[0][1]).isdecimal()
             and path.endswith("[i0]") and path[:-4].isidentifier()}
    return sizes.get(parent, 0)>0 and all(
        sizes.get(c)==sizes[parent] and c in graph.edges and graph.edges[c].expression==parent
        for c in children)


def bind_atomic(facts, graph, report, triggers, includes, lines, rows):
    registrations = Counter(name for name, _, _ in facts["registrations"])
    forbidden = set(facts["invalidWrites"]) | set(facts["destroyed"]) | set(includes)
    effects = {name:(count,escapes) for name,count,_,_,escapes in facts["windowEffects"]}
    projected = {row.split("\t")[2] for row in report if row.startswith("GraphControl49\tControl\t")}
    supported = {row.split("\t")[2] for row in report if row.startswith("Supported\tControl\t")}
    for parent, route, children, *evidence in facts.get("atomicWindows", ()):
        row = f"Partial\tDialog\t{parent}\tExisting window"
        names = {parent, *children}
        indexed = parent.endswith("[i0]")
        if indexed and not _same_grid(parent, children, rows, graph):
            continue
        keys = {shape(name) for name in names}
        if len(keys)!=len(children)+1 or any(n.split("[")[0] in includes for n in names):
            continue
        if (report.count(row)!=1 or parent not in graph.windows or keys & forbidden
                or set(children)!=set(graph.windows[parent]) or not set(children)<=projected & supported
                or any(registrations[name]!=1 for name in keys)
                or effects.get(shape(parent))!=(1,[]) or includes.intersection(route)):
            continue
        origins = [v for field,kind,v in facts["widgetOwners"] if field==shape(parent) and kind=="Dialog"]
        if len(origins)!=1 or not origins[0].startswith("#"):
            continue
        owners = {shape(parent),origins[0]}
        # The local scanner sees an anonymous child when setters precede
        # publication. Only discharge that warning at the exact AST site.
        sites = set(evidence[0]) if indexed and evidence else set()
        if indexed and len(sites)!=len(children):
            continue
        if (any(v in owners and field not in keys for field,_,v in facts["widgetOwners"])
                or any(entry[0] in owners and entry[2] not in sites for entry in facts["unboundChildren"])):
            continue
        if not any(triggers.get(handle)==callback and any(r.startswith(
                f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, TriggerAddEventMapInit.")
                for r in report) for callback,handle in zip(route,route[1:])):
            continue
        if not retirement(lines,report,{parent:children},children,includes,indexed=indexed):
            continue
        graph.atomic_windows[parent] = tuple(children)
        report[report.index(row)] = (f"Supported\tDialog\t{parent}\tAtomic startup family. "
                                     "Explicit absence, ordered stock children and layout checked.")
        report.append(f"AtomicWindow50\tDialog\t{parent}\t{','.join(children)}\t"+"\t".join(route))


def capture_family(checks, key, owner, members, loops):
    """Check each bank slot independently of the current player roster."""
    suffix = '+"_"+IntToString(i0)' if loops else ''
    parent = f'"{key}"{suffix}'
    live = parent+'+"Live"' if loops else f'"{key}Live"'
    if loops:
        checks.append(f'    i0=0; while (i0<{loops[0][1]}) {{')
    checks.append(f'    if (!UMSF49_FixedCell({parent},0,UMS_LoadBool({live}),true)) {{ return false; }}')
    capture = []
    for member in members:
        child = binding_key(member,"Control")
        checks.append(f'    if (!UMSF50_FamilySlot({parent},"{child}"{suffix})) {{ return false; }}')
        if loops:
            capture.append(galaxy("SeatFamilyCapture50").strip().replace("@parent",owner).replace("@child",member))
    if loops:
        checks.append('    i0+=1; }')
    return "".join(" "+part for part in capture)
