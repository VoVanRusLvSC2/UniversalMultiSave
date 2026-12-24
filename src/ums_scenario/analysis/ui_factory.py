"""Rebuild simple image dialogs without invoking the original gameplay callback."""

import re
import json

from ..source import clean
from ..frontend.recovery_ast import _parser_input, _worker_parser


def image_builders(source, pairs=None):
    """Project pure image factories and adjacent handle bindings from Recovery."""
    if "libNtve_gf_CreateDialogItemImage" not in source:
        return {}
    vm, _ = _worker_parser()
    from ..templates import galaxy
    hidden=galaxy("RetainDialogControl").strip() if pairs is not None else ""
    result=json.loads(vm.get("umsImageBuilders")(_parser_input(source), pairs is not None, hidden))
    if pairs is None or not result:
        return result
    pairs.update(result["owned"])
    return result["builders"]


def worker_images(runtime, other):
    """Match literal image creation paired with a direct worker-owned destroy."""
    from ..presentation import binding_key
    recipes = {}
    patches = []
    if "libNtve_gf_CreateDialogItemImage" not in runtime or "DialogControlDestroy" not in runtime:
        return runtime, {}
    from bisect import bisect_left
    from ..frontend.recovery_ast import _vm
    vm = _vm() if len(runtime)>=4194304 else _worker_parser()[0]
    if len(runtime)>=4194304:
        vm.set_memory_limit(768*1024*1024)
    parse = vm.get("umsWorkerImages")
    text = _parser_input(runtime)
    prefix = ""
    if "{" not in clean(runtime):
        prefix = "void Worker(){\n"
    facts = json.loads(parse(prefix+text+("\n}" if prefix else "")))
    if not facts or not facts["sites"]:
        return runtime, {}
    outside = json.loads(parse(_parser_input(other)))
    if not outside:
        return runtime, {}
    hidden = set(facts["hidden"]) | set(outside["hidden"])
    if hidden.intersection({"Color", "StringToText", "DialogControlLastCreated",
                            "DialogLastCreated", "DialogControlDestroy",
                            "libNtve_gf_CreateDialogItemImage"}):
        return runtime, {}
    from collections import defaultdict
    writes = defaultdict(list)
    drops = defaultdict(list)
    for name,value in facts["writes"]+outside["writes"]:
        writes[name].append(value.removeprefix("UMSL47_"))
    for name,start,end in facts["drops"]:
        drops[name].append((start,end))
    for name,_,_ in outside["drops"]:
        drops[name].append((-1,-1))
    def unique(name, getter, invalid):
        return name not in hidden and [v for v in writes[name] if v!=invalid]==[getter+"()"]
    extra = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]",text))]
    def offset(pos):
        pos -= len(prefix)
        return pos-bisect_left(extra,pos)
    for start,end,bound,field,parent in facts["sites"]:
        if not field.startswith("gv_") or not parent.startswith("gv_"):
            continue
        if not unique(field,"DialogControlLastCreated","c_invalidDialogControlId"):
            continue
        if not unique(parent,"DialogLastCreated","c_invalidDialogId") or drops[parent]:
            continue
        hits = drops[field]
        if not hits or any(left<0 for left,_ in hits):
            continue
        start,end,bound = map(offset,(start,end,bound))
        # The tracked constructor retires every old alias before returning
        # a recycled ID. Bind only here and after successful recreation.
        key = binding_key(field, "Control")
        create = "UMSX_" + runtime[start:end].removeprefix("UMSX_")
        recipes[field] = (parent, create)
        patches.append((start, end, create))
        patches.append((bound, bound, f' UMSX_Key("{key}",0,{field});'))
        for left,right in hits:
            left,right = offset(left),offset(right)
            release = f'UMSX_Key("{key}",0,0); {field}=c_invalidDialogControlId;'
            patches.append((left, right, "{ " + runtime[left:right] + " " + release + " }"))
    for a,b,replacement in sorted(patches, reverse=True):
        runtime = runtime[:a] + replacement + runtime[b:]
    return runtime, recipes


def worker_transfer(child, recipe, capture=None):
    """Validate the live owner before getters, replay or destruction."""
    from ..templates import galaxy
    parent, create = recipe
    save = capture is not None
    guard = galaxy("WorkerImageGuard").replace("@error", "UMS.Block" if save else "UMS.VerifyError")
    body = capture if save else galaxy("WorkerImagePrepare")
    return (guard + body).replace("@child", child).replace("@parent", parent).replace("@create", create)
