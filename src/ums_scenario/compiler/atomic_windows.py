"""Validate one-shot helper families which may be absent in an early save."""
from .ui_candidates import Origin, slots as candidate_slots
import re

from ..analysis.object_registry import ObjectRegistry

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


def bind_atomic(facts, graph, report, triggers, includes, lines, rows, clocks=None):
    registry = ObjectRegistry(facts)
    effects = {name:(count,escapes) for name,(count,_,_,escapes) in registry.surfaces.items()}
    projected = {row.split("\t")[2] for row in report if row.startswith("GraphControl49\tControl\t")}
    supported = {row.split("\t")[2] for row in report if row.startswith("Supported\tControl\t")}
    pending = candidate_slots(report, Origin.ISOLATED)
    for parent, route, children, *evidence in facts.get("atomicWindows", ()):
        row = f"Partial\tDialog\t{parent}\tExisting window"
        names = {parent, *children}
        indexed = parent.endswith("[i0]")
        if indexed and not _same_grid(parent, children, rows, graph):
            continue
        keys = {shape(name) for name in names}
        if len(keys)!=len(children)+1 or any(n.split("[")[0] in includes for n in names):
            continue
        if indexed and parent in pending:
            row = report[pending[parent]]
        if (report.count(row)!=1 or parent not in graph.windows or keys & set(includes)
                or set(children)!=set(graph.windows[parent]) or not set(children)<=projected & supported
                or effects.get(shape(parent))!=(1,[]) or includes.intersection(route)):
            continue
        # The local scanner sees an anonymous child when setters precede
        # publication. Only discharge that warning at the exact AST site.
        sites = set(evidence[0]) if indexed and evidence else set()
        if indexed and len(sites)!=len(children):
            continue
        if not registry.private_family(parent, children, sites):
            continue
        elapsed = len(evidence)==2 and evidence[1]=="elapsed"
        if elapsed:
            callback, handle = route[:2]
            clock = (clocks or {}).get(handle, "")
            if not indexed or not re.fullmatch("OnceClock[0-9a-f]{14}", clock):
                continue
            event = "TriggerAddEventTimeElapsed"
            pairs = [(callback,handle)]
        else:
            event = "TriggerAddEventMapInit"
            pairs = zip(route,route[1:])
        if not any(triggers.get(handle)==callback and any(r.startswith(
                f"Supported\ttrigger\t{handle}\tSingle startup binding {callback}, {event}.")
                for r in report) for callback,handle in pairs):
            continue
        if not retirement(lines,report,{parent:children},children,includes,indexed=indexed):
            continue
        if elapsed:
            if not graph.once_windows:
                lines.append(galaxy("OnceWindow50"))
            graph.once_windows[parent] = clock
            report.append(f"OnceWindow50\tDialog\t{parent}\t{handle}\t{clock}")
        graph.atomic_windows[parent] = tuple(children)
        report[report.index(row)] = (f"Supported\tDialog\t{parent}\tAtomic startup family. "
                                     "Explicit absence, ordered stock children and layout checked.")
        report.append(f"AtomicWindow50\tDialog\t{parent}\t{','.join(children)}\t"+"\t".join(route))


def capture_family(checks, key, owner, members, loops, clock=None):
    """Check each bank slot independently of the current player roster."""
    suffix = '+"_"+IntToString(i0)' if loops else ''
    parent = f'"{key}"{suffix}'
    live = parent+'+"Live"' if loops else f'"{key}Live"'
    if clock:
        checks.append(f'    if (!UMSF50_OnceWindow("{clock}")) {{ return false; }}')
    if loops:
        checks.append(f'    i0=0; while (i0<{loops[0][1]}) {{')
    checks.append(f'    if (!UMSF49_FixedCell({parent},0,UMS_LoadBool({live}),true)) {{ return false; }}')
    capture = []
    if clock:
        capture.append(f'if (i0==0 && !UMSF50_OnceWindow("{clock}")) {{ return; }}')
    for member in members:
        child = binding_key(member,"Control")
        checks.append(f'    if (!UMSF50_FamilySlot({parent},"{child}"{suffix})) {{ return false; }}')
        if loops:
            capture.append(galaxy("SeatFamilyCapture50").strip().replace("@parent",owner).replace("@child",member))
    if loops:
        checks.append('    i0+=1; }')
    return "".join(" "+part for part in capture)
