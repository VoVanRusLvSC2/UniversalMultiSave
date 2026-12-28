"""Index functions from tokens and propagate suspension effects through calls."""

from contextvars import ContextVar
from dataclasses import dataclass
from functools import lru_cache

from ..native import core

from ..parser.lexer import pairs, tokens
from .library_effects import LIBRARY_WAITS

DEPENDENCY_WAITS = ContextVar("ums_dependency_waits", default=frozenset())


# Native suspension points in TriggerLibs/natives.galaxy. TriggerExecute
# only blocks when its third argument is true. Treat computed flags as possible waits.
NATIVE_WAITS = frozenset(
    """
    AnimLengthQueryWait AnimWait BankWait WaitForCutsceneToEnd
    GameWaitForResourcesToComplete WaitForProfilerLoggingToEnd PortraitWaitForLoad
    SoundWait SoundLengthQueryWait SoundtrackWait Wait TransmissionWait
    TriggerWaitForTrigger UnitWaitUntilIdle UnitGroupWaitUntilIdle
""".split()
)


TRANSMISSIONS = {"TransmissionSendForPlayerSelect": 13, "TransmissionSendForPlayer": 12}


@lru_cache(maxsize=8)
def _effects(dependencies):
    return core.Effects(sorted(NATIVE_WAITS | LIBRARY_WAITS | dependencies))


def may_suspend(stream, ends, index):
    name = stream[index].text
    if name in TRANSMISSIONS or name in {"TriggerExecute", "libNtve_gf_TriggerExecuteByName"}:
        end = ends[index + 1]
        j = index + 2
        args = [j]
        while j < end:
            if stream[j].text == ",":
                args.append(j + 1)
            j = ends.get(j, j) + 1
        expected = TRANSMISSIONS.get(name, 3)
        if len(args) != expected:
            return True
        if name in TRANSMISSIONS:
            # WaitUntilDone is argument 11. Never infer it from the final selection flag.
            start, end = args[10], args[11] - 1
        else:
            start = args[-1]
        while start < end and stream[start].text == "(" and ends[start] == end - 1:
            start += 1
            end -= 1
        return end != start + 1 or stream[start].text != "false"
    return (
        name in NATIVE_WAITS
        or name in LIBRARY_WAITS
        or name in DEPENDENCY_WAITS.get()
        or name in {"TriggerExecuteWait", "UMS_FilmCampaign"}
        or name.startswith("WaitFor")
    )


def wait_calls(source):
    """Return possible suspensions in executable fragments, including nested arguments."""
    if core is not None:
        yield from _effects(frozenset(DEPENDENCY_WAITS.get())).wait_calls(source)
        return
    stream = list(tokens(source))
    ends = pairs(stream)
    for i, t in enumerate(stream[:-1]):
        if (
            t.kind == "name"
            and stream[i + 1].text == "("
            and may_suspend(stream, ends, i)
        ):
            yield t.text, t.line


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


def _fragment_functions(source):
    stream = list(tokens(source))
    ends = pairs(stream)
    i = 0
    while i < len(stream):
        if stream[i].text != "{":
            i += 1
            continue
        end = ends[i]
        if i >= 4 and stream[i - 1].text == ")":
            opening = ends[i - 1]
            if opening >= 2 and stream[opening - 1].kind == "name":
                indices = [
                    j
                    for j in range(i + 1, end - 1)
                    if stream[j].kind == "name"
                    and stream[j + 1].text == "("
                    and stream[j].text not in {"if", "for", "while", "switch"}
                ]
                yield Function(
                    stream[opening - 1].text,
                    stream[opening - 2].text,
                    source[stream[opening].end : stream[i - 1].start],
                    source[stream[i].end : stream[end].start],
                    stream[opening - 1].line,
                    [(stream[j].text, stream[j].line) for j in indices],
                    [
                        (stream[j].text, stream[j].line)
                        for j in indices
                        if may_suspend(stream, ends, j)
                    ],
                    stream[opening - 2].start,
                    stream[i].end,
                    stream[end].start,
                )
        i = end + 1


def functions(source):
    """Use Recovery declaration and call nodes, mapping offsets back to original tokens."""
    from ..frontend.recovery_ast import index
    if "{" not in source:
        return
    tree = index(source)
    if core is not None:
        declarations = None
        if not tree["errors"]:
            declarations = (
                [(pos, name) for pos, _, name in tree["functions"]],
                [(pos, owner, name) for pos, _, owner, name, _ in tree["calls"]],
            )
        engine = _effects(frozenset(DEPENDENCY_WAITS.get()))
        for name, kind, args, body, line, start, sites, waits in engine.functions(source, declarations):
            yield Function(name, kind, source[slice(*args)], source[slice(*body)], line,
                           sites, waits, start, body[0], body[1])
        return
    if tree["errors"]:
        # Some custom fragments use extended syntax (notably switch and do).
        # Their conservative token pass is explicitly identified in the audit.
        yield from _fragment_functions(source)
        return
    stream = list(tokens(source))
    ends = pairs(stream)
    offsets = {t.start:i for i,t in enumerate(stream)}
    by_owner = [[] for _ in tree["functions"]]
    for pos, _, owner, name, arity in tree["calls"]:
        i = offsets[pos]
        by_owner[owner].append((name, i))
    for owner, (pos, _, name) in enumerate(tree["functions"]):
        i = offsets[pos]
        close = ends[i+1]
        opening = close+1
        end = ends[opening]
        if stream[i].text != name or stream[opening].text != "{":
            raise ValueError(f"Recovery declaration mismatch at {name}, line {stream[i].line}")
        sites = by_owner[owner]
        yield Function(name, stream[i-1].text, source[stream[i+1].end:stream[close].start],
                       source[stream[opening].end:stream[end].start], stream[i].line,
                       [(n, stream[j].line) for n,j in sites],
                       [(n, stream[j].line) for n,j in sites if may_suspend(stream,ends,j)],
                       stream[i-1].start, stream[opening].end, stream[end].start)


def suspending(definitions):
    if core is not None:
        return core.suspending([(fn.name, [name for name, _ in fn.calls], bool(fn.waits))
                                for fn in definitions])
    parents = {}
    live = set()
    for f in definitions:
        for name, _ in f.calls:
            parents.setdefault(name, set()).add(f.name)
        if f.waits:
            live.add(f.name)
    pending = list(live)
    while pending:
        for name in parents.get(pending.pop(), ()):
            if name not in live:
                live.add(name)
                pending.append(name)
    return live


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
    if core is not None:
        candidates = set(helpers).union(LIBRARY_WAITS, DEPENDENCY_WAITS.get())
        registrations = None
        if not tree["errors"]:
            registrations = [(node["handle"], node["callback"], node["line"])
                             for node in tree["triggers"] if node["callback"]]
        yield from core.custom_entries(source, candidates, registrations)
        return
    stream = list(tokens(source))
    depth = 0
    handles = set()
    for i, tok in enumerate(stream[:-2]):
        if tok.text == "{":
            depth += 1
        elif tok.text == "}":
            depth -= 1
        elif depth == 0 and tok.text == "trigger" and stream[i + 2].text in (";", "="):
            handles.add(stream[i + 1].text)
    if not tree["errors"]:
        for node in tree["triggers"]:
            callback = node["callback"]
            if callback and (callback in helpers or callback in LIBRARY_WAITS or callback in DEPENDENCY_WAITS.get()):
                handle = node["handle"]
                yield handle if handle in handles else None, callback, node["line"]
        return
    for i, tok in enumerate(stream[:-3]):
        if tok.text != "TriggerCreate" or stream[i + 1].text != "(":
            continue
        target = stream[i + 2]
        if target.kind != "string" or stream[i + 3].text != ")":
            continue
        callback = target.text[1:-1]
        if (
            callback not in helpers
            and callback not in LIBRARY_WAITS
            and callback not in DEPENDENCY_WAITS.get()
        ):
            continue
        name = None
        if (
            i >= 3
            and stream[i - 1].text == "="
            and stream[i - 2].text in handles
            and stream[i - 3].text not in (".", "trigger")
        ):
            name = stream[i - 2].text
        yield name, callback, tok.line
