"""Find eventless library callbacks dispatched exclusively by generated map workers."""

import json
from collections import Counter
from dataclasses import dataclass

from ..frontend.recovery_ast import index, _signatures, imported_clocks
from ..parser.lexer import tokens
from .call_graph import Function, functions


@dataclass
class LibraryLoop:
    fn: Function
    uses: Counter
    clocks: tuple = ()
    owner: int = 0


def clock_readers(library, source, tree, selected):
    """Match every external occurrence to one transferred callback's clock reads."""
    owners = {callback: handle for handle, callback in selected.items()}
    reads = {}
    for start, end, owner, name, arity in tree["calls"]:
        if name != "TimerGetElapsed" or arity != 1 or owner < 0:
            continue
        handle = owners.get(tree["functions"][owner][2])
        if not handle:
            continue
        args = list(tokens(library[start:end]))
        if len(args) == 4 and args[2].kind == "name":
            line = library.count("\n", 0, start) + 1
            reads.setdefault(args[2].text, []).append((handle, name, line))
    observed = imported_clocks(library, source, reads)
    result = {}
    for timer, accesses in observed.items():
        sites = reads[timer]
        handlers = {key for key, _, _ in sites}
        if len(handlers) == 1 and Counter((name, line) for _, name, line in sites) == Counter(map(tuple, accesses)):
            result.setdefault(sites[0][0], []).append(timer)
    return result


def dispatch_sites(source, handle):
    """Match all references to a single direct, asynchronous start or stop."""
    if handle not in source:
        return []
    ast = index(source)
    if ast["errors"]:
        raise ValueError("unparsed caller")
    matches = []
    for start, end, _, name, arity in ast["calls"]:
        if name not in ("TriggerStop", "TriggerExecute") or handle not in source[start:end]:
            continue
        row = list(tokens(source[start:end]))
        if len(row) < 4 or row[2].text != handle:
            continue
        args = [t.text for t in row]
        if (args != ["TriggerStop", "(", handle, ")"] and
                (arity != 3 or len(row) != 8 or args[4] not in ("true", "false") or
                 args != ["TriggerExecute", "(", handle, ",", args[4], ",", "false", ")"])):
            raise ValueError("indirect or synchronous dispatch")
        matches.append((start + row[2].start, name))
    if {t.start for t in tokens(source) if t.text == handle} != {pos for pos, _ in matches}:
        raise ValueError("handle escapes direct dispatch")
    return matches


def candidates(files, source, proven, callbacks, risks):
    selected = {h: cb for h, cb in callbacks.items() if h in risks and proven.get(h) == [cb, []]}
    if not selected:
        return {}
    library = "\n".join(files.values())
    tree = index(library)
    if tree["errors"]:
        return {}
    definitions = {fn.name: fn for fn in functions(library)}
    local = set(definitions) | {name for _, _, name in index(source)["functions"]}
    stream = list(tokens(library))
    uses = Counter(t.text for t in stream)
    creation = {r["handle"]: r["owner"] for r in tree["triggers"]
                if r["name"] == "TriggerCreate" and r["handle"] in selected}
    flags = Counter()
    for start, end, owner, name, arity in tree["calls"]:
        if name != "TriggerEnable" or arity != 2:
            continue
        args = [t.text for t in tokens(library[start:end])]
        if (len(args)==6 and args[4] in ("true", "false") and creation.get(args[2]) == owner):
            flags[args[2]] += 1
    map_names = {t.text for t in tokens(source)}
    core = json.loads(_signatures())["core"]
    found = {}
    for handle, callback in selected.items():
        fn = definitions.get(callback)
        if not fn or not fn.waits or any(name != "Wait" for name, _ in fn.waits):
            continue
        # The owner proof has already established the one startup create.
        # Only the declaration, constructor and optional literal enable are allowed.
        if handle not in creation or uses[handle] != 2 + flags[handle] or uses['"' + callback + '"'] != 1:
            continue
        if callback in map_names or '"' + callback + '"' in map_names or uses[callback] != 1:
            continue
        if any(name in local or name not in core or name.startswith(("Event", "AI", "DataTable"))
               or ("Trigger" in name and name not in ("TriggerIsEnabled", "TriggerExecute"))
               for name, _ in fn.calls):
            continue
        try:
            sites = Counter(name for _, name in dispatch_sites(source, handle))
        except ValueError:
            continue
        if sites["TriggerExecute"]:
            found[handle] = LibraryLoop(fn, sites)
    if found:
        for handle, names in clock_readers(library, source, tree, {k:selected[k] for k in found}).items():
            found[handle].clocks = tuple(sorted(names))
    return found
