"""Index functions from tokens and propagate suspension effects through calls."""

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


def syntax(source):
    from ..frontend.recovery_ast import index
    if "{" not in source:
        return None
    tree = index(source)
    if tree["errors"]:
        return None
    return (
        [(pos, name) for pos, _, name in tree["functions"]],
        [(pos, owner, name) for pos, _, owner, name, _ in tree["calls"]],
    )


def functions(source):
    """Use Recovery declaration and call nodes, mapping offsets back to original tokens."""
    if "{" not in source:
        return
    engine = current_effects()
    for name, kind, args, body, line, start, sites, waits in engine.functions(source, syntax(source)):
        yield Function(name, kind, source[slice(*args)], source[slice(*body)], line,
                       sites, waits, start, body[0], body[1])


def suspending(definitions):
    return core.suspending([(fn.name, [name for name, _ in fn.calls], bool(fn.waits))
                            for fn in definitions])


def describe(sources):
    results = {}
    items = []
    for path, text in sources.items():
        for fn in functions(text):
            items.append(fn)
            results[f"{path}:{fn.line}:{fn.name}"] = {
                "name": fn.name,
                "calls": sorted({n for n, _ in fn.calls}),
                "waitLines": [line for _, line in fn.waits],
            }
    blocked = suspending(items)
    for entry in results.values():
        entry["canSuspend"] = entry["name"] in blocked
    return results


def custom_entries(source, helpers):
    """Report custom trigger subscriptions whose callbacks can suspend outside GUI workers."""
    from ..frontend.recovery_ast import index
    tree = index(source)
    candidates = set(helpers).union(LIBRARY_WAITS, DEPENDENCY_WAITS.get())
    registrations = None
    if not tree["errors"]:
        registrations = [(node["handle"], node["callback"], node["line"])
                         for node in tree["triggers"] if node["callback"]]
    yield from core.custom_entries(source, candidates, registrations)
