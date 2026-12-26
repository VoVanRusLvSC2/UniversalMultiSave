"""Find native creation handoffs on either side of one direct zero-tick wait."""
import json
from functools import lru_cache
from typing import NamedTuple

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


def pending_ui(tree, code, declarations, data, destinations=None):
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
            if not isinstance(first, str) or not isinstance(last, str) or "Dialog" not in first:
                continue
            if "LastCreated" not in last and "DialogControlSetPosition" not in last:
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
            bounds = {(value,size) for name,path in refs for size,(literal,value)
                      in zip(fields[name],path) if not literal}
            found[pc] = (child,ctor,captured,sorted(bounds))
            if destinations is not None:
                destinations[pc]=(target,child)
    return found


class StageCase(NamedTuple):
    step: int
    child: bool
    constructor: str
    guards: list
    indices: tuple


def stage_handoffs(handoffs, fields, body=""):
    """Project only constructor operands proven by umsPendingUI into saved slots."""
    from ..parser.lexer import tokens
    from ..frontend.calls import calls
    slots=dict(fields)
    fixed = {}
    if body and any(plan[3] for plan in handoffs.values()):
        vm, _ = _worker_parser()
        source = _parser_input("bool Frame(bool testConds,bool runActions){\n"+body+"\n}")
        fixed = dict(json.loads(vm.get("umsFrameIndices")(source)))
    result=[]
    for pc,(child,ctor,captured,bounds) in sorted(handoffs.items()):
        if not captured.issubset(slots):
            raise ValueError("Missing constructor operand in wait frame")
        refs={var:slots[var]+"[i]" for var in captured}
        # Preserve text, quoted names and library symbols.
        for t in reversed(list(tokens(ctor))):
            if t.kind=="name" and t.text in refs:
                ctor=ctor[:t.start]+refs[t.text]+ctor[t.end:]
        guards=[f"{refs[var]}<0 || {refs[var]}>={size}" for var,size in bounds]
        # Range checks alone allow a damaged frame to overwrite a sibling.
        for var in sorted({name for name, _ in bounds} & fixed.keys()):
            guards.append(f"{refs[var]}!={fixed[var]}")
        if child:
            guards.append(next(calls(ctor)).args[0]+"<=0")
        indices = tuple((slots[var], size, fixed.get(var)) for var, size in bounds)
        result.append(StageCase(pc, child, ctor, guards, indices))
    return result


def index_checks(plans, workers):
    """Reject invalid destinations before load can retire any live window."""
    from ..templates import galaxy
    for owner in sorted(workers):
        for case in plans.get(owner, ()):
            for slot, limit, exact in case.indices:
                key = slot.removeprefix("uwData")
                if not key.startswith("int") or not key[3:].isdecimal():
                    raise ValueError(f"Expected integer frame index, got {slot}")
                yield (galaxy("CheckHandoffIndex").replace("@owner", str(owner))
                       .replace("@step", str(case.step)).replace("@slot", key)
                       .replace("@limit", limit).replace("@expected", exact or "-1"))


def emit_staging(plans,workers):
    """The bank still owns the emergency snapshot during phase 19."""
    from ..templates import galaxy
    functions=[]
    routes=[]
    for owner,(_,worker,_,_) in sorted(workers.items()):
        sites=worker.count("uwHandoffNew=uwHandoff[uwSlot]")
        if not sites:
            continue
        entries=plans.get(owner,())
        if sites!=len(entries) or len({entry[0] for entry in entries})!=sites:
            raise ValueError(f"Missing or ambiguous UI replay plan for worker {owner}")
        cases=[]
        for pc,child,ctor,guards,_ in entries:
            check=" || ".join(guards) or "false"
            cases.append(galaxy("StageHandoffCase").replace("@pc",str(pc))
                .replace("@child",str(child).lower()).replace("@invalid",check)
                .replace("@create",ctor))
        functions.append(galaxy("StageHandoffOwner").replace("@owner",str(owner))
                         .replace("@cases","\n".join(cases)))
        routes.append(f"    if (owner=={owner}) {{ return UMSW_StageUI{owner}(i,step); }}")
    if not routes:
        return ""
    return "\n".join(functions)+"\n"+galaxy("StageHandoff").replace("@routes","\n".join(routes))


def profile_reads(tree, code, scalars):
    """Recover the implicit bank for an adjacent read in a fresh worker."""
    if not code:
        return {}
    result = {}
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
            if not i or i+1 >= len(nodes) or delay not in ("0", "0.0"):
                continue
            first, last = nodes[i-1], nodes[i+1]
            if not isinstance(first, str) or not isinstance(last, tuple):
                continue
            if "BankLoad" not in first or not str(last[0]).startswith("if"):
                continue
            vm, _ = _worker_parser()
            src = "void Check(){\n"+first+"\n"+last[0]+"{}\n}"
            raw = vm.get("umsProfileRead")(_parser_input(src))
            if not raw:
                continue
            key, player = json.loads(raw)
            if ("int", player) not in scalars:
                continue
            ast = index(code)
            if ast["errors"] or any(fn in {"BankLoad","BankLastCreated","BankValueGetAsInt"}
                                    for _, _, fn in ast["functions"]):
                continue
            result[pc] = (key, player)
    return result


@lru_cache(maxsize=1)
def _profile_labels(code):
    vm, _ = _worker_parser()
    return json.loads(vm.get("umsDialogBuilders")(_parser_input(code), True, "[]", False, "[]", True))


def bind_profile_label(tree, code, name, profiles, destinations):
    """Use a private once-bound label only in a new worker's implicit register."""
    if not profiles or not destinations or "uwProfileResume" in code:
        return False
    labels = [label for owner, label in _profile_labels(code) if owner == name]
    if len(labels) != 1 or (labels[0], True) not in destinations.values():
        return False
    blocks = [tree]
    while blocks:
        nodes = blocks.pop()
        for i, node in enumerate(nodes):
            if isinstance(node, str):
                continue
            pc, child = node
            if not isinstance(pc, int):
                blocks.append(child)
                continue
            if pc not in profiles:
                continue
            branch = nodes[i+1][1]
            if len(branch) != 1 or not isinstance(branch[0], str):
                continue
            vm, _ = _worker_parser()
            src = "void Setter(){\n"+branch[0]+"\n}"
            bound = vm.get("umsProfileSetter")(_parser_input(src), labels[0])
            if bound:
                branch[0] = f"if (uwProfileResume) {{ {bound} }} else {{ {branch[0]} }}"
                return labels[0]
    return False
