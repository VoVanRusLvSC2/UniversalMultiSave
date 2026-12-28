"""Keep a bounded retirement witness for closed, placed revealer fields."""
import json
import math
import re
from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import SDK, _parser_input, _sdk_chunks
from ..templates import galaxy


def _query():
    bundle = "\n".join((*_sdk_chunks(), (SDK/"vision_id.js").read_text(encoding="utf-8")))
    return RecoveryQueries(bundle, False).get("umsVisionIds")


def verified_whole(program, rows, lowered):
    """Match field operations across worker extraction and unrelated helper clones."""
    candidates = _candidates(rows)
    if not candidates or "VisRevealerLastCreated" not in program:
        return {}
    query = _query()

    def traces(source, keys, lifted):
        records = json.loads(query(_parser_input(source), json.dumps(list(keys)), False, True, lifted))
        return {key: (len(values), sorted(ops)) for key, values, *tail in records
                for ops in tail if values and all(value == "entire" for value in values)}

    before = traces(program, candidates, False)
    if not before:
        return {}
    after = traces("\n".join(lowered), before, True)
    return {candidates[key]: (record[0], 1) for key, record in before.items()
            if after.get(key) == record}


def placed_ids(source, rows, ids, motion=()):
    if "VisRevealerLastCreated" not in source or not (
            "RegionEntireMap" in source or ids and "RegionFromId" in source):
        return {}
    candidates = _candidates(rows)
    if not candidates:
        return {}
    query = _query()
    sites = json.loads(query(_parser_input(source), json.dumps(list(candidates)), bool(ids) and set(ids)<=set(motion)))
    recipes = {int(key): i for i, key in enumerate(ids, 4)}
    recipes["entire"] = 1
    result = {}
    for key, values in sites:
        if not values:
            result[candidates[key]] = (0, 0)
        elif all(value in recipes for value in values):
            options = tuple(sorted({recipes[value] for value in values}))
            if len(options) <= 32:
                result[candidates[key]] = (len(values), options[0] if len(options)==1 else options)
    return result


def _candidates(rows):
    candidates = {}
    budget = 256
    for path, kind, axes in rows:
        if kind != "revealer" or any(not str(n).isdecimal() for _, n in axes):
            continue
        size = math.prod(int(n) for _, n in axes)
        if 0 < size <= budget:
            candidates[re.sub(r"\[i\d+\]", "[]", path)] = path
            budget -= size
    return candidates


def needs_witness(value):
    return isinstance(value, tuple) or value >= 4


def reject_recipe(expr, allowed):
    """Apply the same closed set on capture, bank validation and readback."""
    if not isinstance(allowed, tuple):
        return f"{expr}!={allowed}"
    return "(" + " && ".join(f"{expr}!={choice}" for choice in allowed) + ")"


def verified_sources(program, rows, ids, lowered, motion=()):
    """Match all cursor and lifecycle operations across lifted function bodies."""
    from collections import Counter
    from ..frontend.recovery_ast import call_sites
    placed = placed_ids(program, rows, ids, motion)
    if not placed:
        return {}
    routes = {"VisRevealerCreate", "VisRevealerLastCreated", "VisRevealerDestroy", "VisRevealerEnable"}
    before = call_sites(program, routes)
    after = [call_sites(part, routes) for part in lowered]
    if before is None or None in after:
        return {}
    counts = Counter(name for part in after for _, _, name in part)
    return placed if counts == Counter(name for _, _, name in before) else {}


def witness(ordinal, axes):
    index = "0"
    for axis, width in axes:
        index = f"({index}*{width}+{axis})"
    return f"umsr50Retired{ordinal}[{index}]"


def release_worker(entries, recipes):
    if not any(map(needs_witness, recipes.values())):
        return ""
    arrays, cells, variables = [], [], set()
    for i, (path, axes, _) in enumerate(entries):
        if not needs_witness(recipes.get(path, 0)):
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
