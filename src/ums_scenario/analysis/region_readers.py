"""Prove which region arguments cannot leak a handle to another owner."""
from contextvars import ContextVar

from ..frontend.recovery_ast import _analysis
from ..native import core

DEPENDENCY_FUNCTIONS = ContextVar("ums_region_functions", default=())


STOCK_READERS = frozenset(core.STOCK_REGION_READERS)


def region_readers(definitions, inherited=()):
    return frozenset(core.region_readers(definitions, set(inherited), _analysis()))


def map_readers(definitions):
    # A local override can invalidate a dependency several helpers away.
    return region_readers((*DEPENDENCY_FUNCTIONS.get(), *definitions),
                          STOCK_READERS.union(core.NATIVE_REGION_READERS))


if __name__ == "__main__":
    import sys
    from pathlib import Path
    from .call_graph import functions
    source = Path(sys.argv[1]).read_text("utf-8-sig")
    found = region_readers(list(functions(source)))
    print(sorted(found))
    if found != STOCK_READERS:
        raise SystemExit("NativeLib region reader signatures changed")
