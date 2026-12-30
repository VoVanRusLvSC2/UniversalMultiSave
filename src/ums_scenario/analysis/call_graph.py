"""Index functions from Recovery and propagate suspension effects through calls."""

from contextvars import ContextVar
from dataclasses import dataclass
from functools import lru_cache

from ..native import core

from .library_effects import LIBRARY_WAITS, NATIVE_WAITS

TRANSMISSIONS = {"TransmissionSendForPlayerSelect": 13, "TransmissionSendForPlayer": 12}
DEPENDENCY_WAITS = ContextVar("ums_dependency_waits", default=frozenset())


@lru_cache(maxsize=8)
def _effects(dependencies):
    return core.Effects(sorted(NATIVE_WAITS | LIBRARY_WAITS | dependencies))


def current_effects():
    return _effects(frozenset(DEPENDENCY_WAITS.get()))


def wait_calls(source):
    """Return possible suspensions in executable fragments, including nested arguments."""
    yield from current_effects().wait_calls(source)


@dataclass(slots=True)
class Function:
    name: str
    kind: str
    arguments: str
    body: str
    line: int
    calls: list
    waits: list
    start: int
    body_start: int
    body_end: int


def functions(source):
    """Use Recovery declaration and call nodes, mapping offsets back to original tokens."""
    if "{" not in source:
        return
    from ..frontend.recovery_ast import tree_analysis
    engine = current_effects()
    for name, kind, args, body, line, start, sites, waits in engine.functions(tree_analysis(), source):
        yield Function(name, kind, source[slice(*args)], source[slice(*body)], line,
                       sites, waits, start, body[0], body[1])


def suspending(definitions):
    return core.suspending([(fn.name, [name for name, _ in fn.calls], bool(fn.waits))
                            for fn in definitions])


def describe(sources):
    import json
    from ..frontend.recovery_ast import tree_analysis
    return json.loads(core.function_report(tree_analysis(), current_effects(), list(sources.items())))


def custom_entries(source, helpers):
    """Report custom trigger subscriptions whose callbacks can suspend outside GUI workers."""
    from ..frontend.recovery_ast import tree_analysis
    candidates = set(helpers).union(LIBRARY_WAITS, DEPENDENCY_WAITS.get())
    yield from core.custom_entries(tree_analysis(), source, candidates)
