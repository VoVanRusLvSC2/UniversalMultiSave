"""Rebuild simple image dialogs without invoking the original gameplay callback."""

import re
import json

from ..source import arguments, clean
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
    masked = clean(runtime)
    all_code = masked + "\n" + clean(other)
    if re.search(r"\bDialog(?:Control)?DestroyAll\s*\(", all_code):
        return runtime, {}
    recipes = {}
    patches = []
    pattern = (r"(?m)^[ \t]*((?:UMSX_)?libNtve_gf_CreateDialogItemImage\(([^\n;]*)\));\s*"
               r"(gv_\w+)\s*=\s*(?:UMSL47_)?DialogControlLastCreated\(\);")
    for m in re.finditer(pattern, runtime):
        if not masked.startswith(("UMSX_", "libNtve_"), m.start(1)):
            continue
        args = arguments(m[2])
        field = m[3]
        if len(args) != 12 or not re.fullmatch(r"gv_\w+", args[0]):
            continue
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
            return [v.strip().removeprefix("UMSL47_") for v in values if v.strip() != invalid] == [factory_name+"()"]
        if not writes(field,"DialogControlLastCreated","c_invalidDialogControlId"):
            continue
        if not writes(parent,"DialogLastCreated","c_invalidDialogId"):
            continue
        recipes[field] = (parent, m[1])
        for hit in hits:
            patches.append((hit.start(), hit.end(), field))
    for a,b,field in sorted(patches, reverse=True):
        runtime = runtime[:a] + "{ " + runtime[a:b] + f" {field}=c_invalidDialogControlId; }}" + runtime[b:]
    return runtime, recipes


def worker_transfer(child, recipe, capture=None):
    """Validate the live owner before getters, replay or destruction."""
    from ..templates import galaxy
    parent, create = recipe
    save = capture is not None
    guard = galaxy("WorkerImageGuard").replace("@error", "UMS.Block" if save else "UMS.VerifyError")
    body = capture if save else galaxy("WorkerImagePrepare")
    return (guard + body).replace("@child", child).replace("@parent", parent).replace("@create", create)
