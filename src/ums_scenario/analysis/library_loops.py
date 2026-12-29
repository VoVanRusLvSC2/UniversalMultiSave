"""Find eventless library callbacks dispatched exclusively by generated map workers."""

import json
from collections import Counter
from dataclasses import dataclass

from ..frontend.recovery_ast import index, _signatures, imported_clocks
from ..native import core
from .call_graph import Function, functions


@dataclass
class LibraryLoop:
    fn: Function
    uses: Counter
    clocks: tuple = ()
    owner: int = 0


def _calls(tree, *names):
    return [tuple(row) for row in tree["calls"] if row[3] in names]


def dispatch_sites(source, handle):
    tree = index(source)
    if tree["errors"]:
        raise ValueError("unparsed caller")
    return core.library_dispatch(source, _calls(tree, "TriggerExecute", "TriggerStop"), handle)


def candidates(files, source, proven, callbacks, risks):
    selected = {h: cb for h, cb in callbacks.items() if h in risks and proven.get(h) == [cb, []]}
    if not selected:
        return {}
    library = "\n".join(files.values())
    tree, host = index(library), index(source)
    if tree["errors"] or host["errors"]:
        return {}
    definitions = {fn.name: fn for fn in functions(library)}
    requested = set(selected.values())
    sites, readers = core.library_candidates(library, source, dict(
        callbacks=selected,
        creation=[(row["handle"], row["owner"]) for row in tree["triggers"]
                  if row["name"] == "TriggerCreate" and row["handle"] in selected],
        functions=[name for _, _, name in tree["functions"]],
        effects={name: (fn.calls, fn.waits) for name, fn in definitions.items() if name in requested},
        local=set(definitions) | {name for _, _, name in host["functions"]},
        natives=set(json.loads(_signatures())["core"]),
        calls=_calls(tree, "TriggerEnable", "TimerGetElapsed"),
        callers=_calls(host, "TriggerExecute", "TriggerStop"),
    ))
    observed = imported_clocks(library, source, readers)
    clocks = core.library_bindings(readers, {k: list(map(tuple, v)) for k, v in observed.items()})
    return {h: LibraryLoop(definitions[selected[h]], Counter(name for _, name in rows),
                           tuple(clocks.get(h, ()))) for h, rows in sites.items()}
