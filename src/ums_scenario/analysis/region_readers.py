"""Prove which region arguments cannot leak a handle to another owner."""
from contextvars import ContextVar
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser, _catalog
from ..native import core

DEPENDENCY_FUNCTIONS = ContextVar("ums_region_functions", default=())


STOCK_READERS = frozenset(core.STOCK_REGION_READERS)


def region_readers(definitions, inherited=()):
    def query(source):
        vm, _ = _worker_parser()
        return json.loads(vm.get("umsRegionReaders")(_parser_input(source)))

    return frozenset(core.region_readers(definitions, set(inherited), query))


def map_readers(definitions):
    # A local override can invalidate a dependency several helpers away.
    return region_readers((*DEPENDENCY_FUNCTIONS.get(), *definitions),
                          STOCK_READERS.union(core.NATIVE_REGION_READERS))


def forwarded_shapes(tree, shared, known):
    for alias, form, writer, origins in core.forwarded_shapes(tree, shared, known):
        yield alias, form, writer, tuple(origins)


def closed_families(rows, definitions, known):
    from .call_graph import NATIVE_WAITS, LIBRARY_WAITS, DEPENDENCY_WAITS
    functions = [(fn.name, [name for name, _ in fn.calls], bool(fn.waits))
                 for fn in (*DEPENDENCY_FUNCTIONS.get(), *definitions)]
    waits = set(NATIVE_WAITS).union(LIBRARY_WAITS, DEPENDENCY_WAITS.get())
    result = core.closed_shapes(rows, functions, waits, _catalog(), known)
    return tuple((kind, tuple(fields)) for kind, fields in result)


def scope_sources(definitions):
    return core.region_scope([fn.name for fn in (*DEPENDENCY_FUNCTIONS.get(), *definitions)])


if __name__ == "__main__":
    import sys
    from pathlib import Path
    from .call_graph import functions
    source = Path(sys.argv[1]).read_text("utf-8-sig")
    found = region_readers(list(functions(source)))
    print(sorted(found))
    if found != STOCK_READERS:
        raise SystemExit("NativeLib region reader signatures changed")
