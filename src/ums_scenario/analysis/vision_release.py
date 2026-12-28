"""Keep a bounded retirement witness for closed, placed revealer fields."""
import json
import math
import re
from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import SDK, _parser_input, _sdk_chunks
from ..templates import galaxy


def placed_ids(source, rows, ids):
    if not ids or "VisRevealerLastCreated" not in source or "RegionFromId" not in source:
        return {}
    candidates = {}
    budget = 256
    for path, kind, axes in rows:
        if kind != "revealer" or any(not str(n).isdecimal() for _, n in axes):
            continue
        size = math.prod(int(n) for _, n in axes)
        if 0 < size <= budget:
            candidates[re.sub(r"\[i\d+\]", "[]", path)] = path
            budget -= size
    if not candidates:
        return {}
    bundle = "\n".join((*_sdk_chunks(), (SDK/"vision_id.js").read_text(encoding="utf-8")))
    query = RecoveryQueries(bundle, False).get("umsVisionIds")
    sites = json.loads(query(_parser_input(source), json.dumps(list(candidates))))
    recipes = {int(key): i for i, key in enumerate(ids, 4)}
    return {candidates[key]: (len(values), recipes[values[0]]) if values else (0,0)
            for key, values in sites if not values or values[0] in recipes}


def witness(ordinal, axes):
    index = "0"
    for axis, width in axes:
        index = f"({index}*{width}+{axis})"
    return f"umsr50Retired{ordinal}[{index}]"


def release_worker(entries, recipes):
    if not any(recipes.values()):
        return ""
    arrays, cells, variables = [], [], set()
    for i, (path, axes, _) in enumerate(entries):
        if not recipes.get(path):
            continue
        size = math.prod(n for _, n in axes)
        arrays.append(f"revealer[{size}] umsr50Retired{i};")
        for axis, width in axes:
            variables.add(axis)
            cells.append(f"    {axis}=0; while ({axis}<{width}) {{")
        cells.append(f"    if ({path}==h) {{ {witness(i,axes)}=h; }}")
        for axis, _ in reversed(axes):
            cells.append(f"    {axis}+=1; }}")
    return (galaxy("VisionRelease50").replace("@arrays","\n".join(arrays))
            .replace("@locals","\n".join(f"    int {name};" for name in sorted(variables)))
            .replace("@cells","\n".join(cells)))


def hook_release(source):
    native = "        VisRevealerDestroy(h);"
    assert source.count(native)==1
    return source.replace(native, "        if (slot>0) { UMSR50_RememberRelease(h); }\n"+native)
