"""Prove which region arguments cannot leak a handle to another owner."""
from collections import Counter
from contextvars import ContextVar
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser

DEPENDENCY_FUNCTIONS = ContextVar("ums_region_functions", default=())


def region_readers(definitions, inherited=()):
    definitions = tuple(definitions)
    counts = Counter(fn.name for fn in definitions)
    readers = {key for key in inherited if key.partition("/")[0] not in counts}
    pending = {}
    for fn in definitions:
        if counts[fn.name] != 1 or "region" not in fn.arguments:
            continue
        source = f"{fn.kind} {fn.name}({fn.arguments}){{\n{fn.body}\n}}"
        vm, _ = _worker_parser()
        requirements = json.loads(vm.get("umsRegionReaders")(_parser_input(source)))
        pending.update(requirements)
    while pending:
        resolved = {key for key, dependencies in pending.items() if readers.issuperset(dependencies)}
        if not resolved:
            break
        readers.update(resolved)
        for key in resolved:
            del pending[key]
    return frozenset(readers)


# Recovery scan of NativeLib.galaxy, SHA-256 13f59d2533c15245778abc92a074e98a811b3e248c7089f4cb4fd76567685fcc.
# Each fact includes the argument count and the zero-based region index.
STOCK_READERS = frozenset(['libNtve_gf_HeightOfRegion/1/0', 'libNtve_gf_UnitInRegion/2/1', 'libNtve_gf_WidthOfRegion/1/0'])


def map_readers(definitions):
    # Prove the combined graph. A local override can invalidate a transitive
    # dependency even if the top-level helper itself has a unique name.
    # Both synchronous native queries consume the region in argument 3.
    # Their results are a count or a snapshot of units, without a region handle.
    return region_readers((*DEPENDENCY_FUNCTIONS.get(), *definitions),
                          STOCK_READERS | {"UnitGroup/5/2","UnitCount/5/2"})


def forwarded_shapes(tree, shared, proven):
    """Geometry can cross an asynchronous handoff only if identity cannot escape.

    A worker can outlive both its source array cell and the shared argument
    slot. Serialize three independent values, never a pointer back to either.
    Each producer/consumer component must close before admitting any member.
    """
    sources = {path: (form, set(needs)) for path, form, needs in tree.get("privateShapes", ())
               if form in {"RegionRect", "RegionCircle"}}
    anchors = {key for key, _, _ in tree.get("startupRegions", ())}
    edges = {}
    for alias, writer, origins, needs in tree.get("shapeArguments", ()):
        if not origins or not proven(needs):
            continue
        identifiers = {alias, writer.split("/")[0], *(path.split(".")[0].split("[")[0] for path in origins)}
        if not shared.isdisjoint(identifiers) or not anchors.isdisjoint(origins):
            continue
        if not all(path in sources and writer in sources[path][1] for path in origins):
            continue
        if len({sources[path][0] for path in origins}) != 1:
            continue
        edges[writer] = alias, origins

    # A rejected sibling writer can invalidate a previously plausible route.
    # Do not let an unverified call turn into a general-purpose reader.
    while edges:
        failed = {writer for writer, (_, origins) in edges.items()
                  if any(not proven(sources[path][1] - edges.keys()) for path in origins)}
        if not failed:
            break
        for writer in failed:
            del edges[writer]
    for writer, (alias, origins) in sorted(edges.items()):
        yield alias, sources[origins[0]][0], writer, tuple(origins)


if __name__ == "__main__":
    import sys
    from pathlib import Path
    from .call_graph import functions
    source = Path(sys.argv[1]).read_text("utf-8-sig")
    found = region_readers(list(functions(source)))
    print(sorted(found))
    if found != STOCK_READERS:
        raise SystemExit("NativeLib region reader signatures changed")


def closed_families(rows, definitions, proven):
    """No alias may be held in an unserialized worker local across a wait."""
    from ..catalog.capabilities import DATA
    from .call_graph import (suspending, NATIVE_WAITS, LIBRARY_WAITS, DEPENDENCY_WAITS,
                             TRANSMISSIONS)
    definitions = (*DEPENDENCY_FUNCTIONS.get(), *definitions)
    blocked = suspending(definitions) | NATIVE_WAITS | set(LIBRARY_WAITS) | DEPENDENCY_WAITS.get()
    known = {name for name, item in json.loads(DATA.read_text("utf-8")).items() if item.get("sdk")}
    graph = {}
    for fn in definitions:
        if fn.name in graph:
            blocked.add(fn.name)
        graph[fn.name] = {name for name, _ in fn.calls}

    def safe(names):
        # Conditional wait calls inside bodies have already been checked
        # argument by argument. A call site without those arguments is opaque.
        if set(names) & (set(TRANSMISSIONS) | {"TriggerExecute", "libNtve_gf_TriggerExecuteByName"}):
            return False
        pending = set(names)
        visited = set()
        while pending:
            name = pending.pop()
            if name in blocked or name.startswith("WaitFor"):
                return False
            if name not in graph and name not in known:
                return False
            visited.add(name)
            pending.update(graph.get(name, set()) - visited)
        return True

    return tuple((kind, tuple(fields)) for kind, fields, needs, calls in rows
                 if proven(needs) and safe(calls))


def scope_sources(definitions):
    """Exclude project and dependency overrides of whole-map lookup and geometry."""
    hidden={"RegionFromId","RegionEntireMap","RegionGetCenter","RegionRandomPoint","RegionContainsPoint",
            "RegionGetBoundsMin","RegionGetBoundsMax","RegionGetAttachUnit"}
    return not any(fn.name in hidden for fn in (*DEPENDENCY_FUNCTIONS.get(),*definitions))
