"""Find native creation handoffs on either side of one direct zero-tick wait."""
import json
from functools import lru_cache

from ..frontend.recovery_ast import _constant_events, _parser_input, _worker_parser, index


@lru_cache(maxsize=1)
def _eligible(code):
    tree = index(code)
    if tree["errors"] or any(fn in {"DialogCreate", "DialogControlCreate", "DialogLastCreated",
                                    "DialogControlLastCreated", "Wait", "StringExternal", "StringToText",
                                    "DialogControlSetPosition", "PlayerGroupAll", "IntToText",
                                    "Color", "ColorWithAlpha", "libNtve_gf_CreateDialogItemButton",
                                    "libNtve_gf_CreateDialogItemLabel"} for _, _, fn in tree["functions"]):
        return {}, set()
    globals_ = {n:tuple(dims) for n, kind, dims, _ in tree["state"]["globals"] if kind == "int"}
    if any(fn in {"DialogDestroy", "DialogControlDestroy", "DialogControlDestroyAll", "DialogDestroyAll"}
           for _, _, _, fn, _ in tree["calls"]):
        return {}, set()
    constants = {n for n, kind in json.loads(_constant_events())["constants"].items() if kind == "int"}
    constants.difference_update(n for n, *_ in tree["state"]["globals"])
    return globals_, constants


def pending_ui(tree, code, declarations, data):
    """Mark only adjacent statements in the same basic block."""
    if not code or "uwHandoff" in code:
        return {}
    numeric = {name for kind, name in data if kind in {"int","fixed"}}
    found = {}
    blocks = [tree]
    while blocks:
        nodes = blocks.pop()
        for i, node in enumerate(nodes):
            if isinstance(node, str):
                continue
            pc, delay = node
            if not isinstance(pc, int):
                blocks.append(delay)
                continue
            if not i or i+1 == len(nodes) or not isinstance(delay, str):
                continue
            first, last = nodes[i-1], nodes[i+1]
            if not isinstance(first, str) or not isinstance(last, str) or "Dialog" not in first or "LastCreated" not in last:
                continue
            vm, _ = _worker_parser()
            end = i+1
            if "DialogControlSetPosition" in last and i+2 < len(nodes) and isinstance(nodes[i+2], str):
                end += 1
                last += "\n"+nodes[end]
            result = vm.get("umsPendingUI")(_parser_input("void Pending(){\n"+first+"\n"+last+"\n}"), _parser_input(delay))
            if not result:
                continue
            child, target, refs, ctor, constants, setup, caption = json.loads(result)
            if bool(setup) != (end == i+2):
                continue
            fields, immutable = _eligible(code)
            names = {name for name, _ in refs}
            if any(name not in fields or len(fields[name]) != len(path) for name, path in refs):
                continue
            indices = {value for _, path in refs for literal,value in path if not literal}
            if any(("int", idx) not in data for idx in indices):
                continue
            # A resumed constructor must never address a different cell.
            # Only prove literal bounds against a known decimal dimension.
            if any(not size.isdecimal() or len(size)>10 or len(value)>10 or int(value)>=int(size)
                   for name,path in refs for size,(literal,value) in zip(fields[name],path) if literal):
                continue
            captured = set(constants).intersection(numeric) | indices
            static = set(constants).difference(captured)
            if not immutable.issuperset(static):
                continue
            if any(n in declarations for n in names.union(static)):
                continue
            prefix = ""
            if caption:
                prefix = "uwHandoffText="+caption+"; "
                captured.add("uwHandoffText")
            nodes[i-1] = prefix+"uwHandoffNew="+ctor+";"
            # Uninterrupted execution keeps the author's original getter.
            # Resumed execution uses the native return value, never a global
            # LastCreated left by another handler or a failed constructor.
            if setup:
                nodes[end] = ""
            nodes[i+1] = (f"if (uwHandoffResume) {{ {setup} {target}=uwHandoffNew; uwHandoffResume=false; }} "
                          f"else {{ {last} }}")
            found[pc] = (child,ctor,captured)
    return found
