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


LITERAL = re.compile(r'(?:-?\d+(?:\.\d+)?|true|false|c_\w+|"(?:\\.|[^"\\])*")')


def worker_images(runtime, other):
    """Match literal image creation paired with a direct worker-owned destroy."""
    from ..presentation import binding_key
    masked = clean(runtime)
    all_code = masked + "\n" + clean(other)
    if re.search(r"\bDialog(?:Control)?DestroyAll\s*\(", all_code):
        return runtime, {}
    recipes = {}
    patches = []
    if "libNtve_gf_CreateDialogItemImage" not in runtime or "DialogControlDestroy" not in runtime:
        return runtime, {}
    from bisect import bisect_left
    from ..frontend.recovery_ast import _vm
    vm = _vm() if len(runtime)>=4194304 else _worker_parser()[0]
    if len(runtime)>=4194304:
        vm.set_memory_limit(768*1024*1024)
    text = _parser_input(runtime)
    parse = vm.get("umsWorkerImages")
    sites = json.loads(parse(text))
    prefix = ""
    if not sites and "{" not in masked:
        prefix = "void Worker(){\n"
        sites = json.loads(parse(prefix+text+"\n}"))
    if not sites:
        return runtime, {}
    extra = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]",text))]
    def offset(pos):
        pos -= len(prefix)
        return pos-bisect_left(extra,pos)
    for start,end,bound,field,args in sites:
        if not re.fullmatch(r"gv_\w+",field) or not re.fullmatch(r"gv_\w+",args[0]):
            continue
        start,end,bound = map(offset,(start,end,bound))
        parent = args[0]
        if not all(LITERAL.fullmatch(a) or re.fullmatch(
                r'StringToText\(""\)|Color\([\d., ]+\)', a) for a in args[1:]):
            continue
        if not re.fullmatch(r'"[^"]+"', args[7]):
            continue
        destroy = rf"\b(?:UMSL47_)?DialogControlDestroy\(\s*{field}\s*\);"
        hits = list(re.finditer(destroy, masked))
        if not hits or len(hits) != len(re.findall(destroy, all_code)):
            continue
        if re.search(rf"\b(?:UMSL47_)?Dialog(?:Control)?Destroy\(\s*{parent}\s*\)", all_code):
            continue
        def writes(name, factory_name, invalid):
            values = re.findall(rf"\b{name}\s*=(?!=)\s*([^;]+);", all_code)
            return [re.sub(r"\s+", "", v).removeprefix("UMSL47_") for v in values if v.strip() != invalid] == [factory_name+"()"]
        if not writes(field,"DialogControlLastCreated","c_invalidDialogControlId"):
            continue
        if not writes(parent,"DialogLastCreated","c_invalidDialogId"):
            continue
        # The tracked constructor retires every old alias before returning
        # a recycled ID. Bind only here and after successful recreation.
        key = binding_key(field, "Control")
        create = "UMSX_" + runtime[start:end].removeprefix("UMSX_")
        recipes[field] = (parent, create)
        patches.append((start, end, create))
        patches.append((bound, bound, f' UMSX_Key("{key}",0,{field});'))
        for hit in hits:
            release = f'UMSX_Key("{key}",0,0); {field}=c_invalidDialogControlId;'
            patches.append((hit.start(), hit.end(), "{ " + runtime[hit.start():hit.end()] + " " + release + " }"))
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
