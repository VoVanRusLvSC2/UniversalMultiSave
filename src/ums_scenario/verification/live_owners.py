"""Check each reported dialog relation in the final emitted Galaxy."""
from collections import Counter
import re

from ..presentation import binding_key


def _join(words):
    return re.sub(r"\bumsLocal_(k|i\d+)_*\b", r"\1", "".join(words))


def _verify_destination(words, ends, call, child):
    """A recreated handle, its liveness gate and the property write must agree."""
    start = call - 1
    while start > 0 and words[start - 1] not in (";", "{", "}"):
        start -= 1
    if _join(words[start:call]) != child + "=":
        raise ValueError(f"Wrong native control destination for {child}")
    start = ends[call + 1] + 1
    if words[start:start + 3] != [";", "if", "("]:
        raise ValueError(f"Missing native property gate for {child}")
    stop = ends[start + 2]
    if _join(words[start + 3:stop]) != child + ">0" or words[stop + 1] != "{":
        raise ValueError(f"Wrong native property gate for {child}")
    payload = _join(words[stop + 2:ends[stop + 1]])
    if payload != f"UMSX_Control(k,{child},false);":
        raise ValueError(f"Wrong native property target for {child}")


def verify_live_owners(stream, ends, rows):
    claims = {}
    raw = {}
    for row in rows:
        if row.startswith("LiveOwnerCheck\t"):
            _, kind, child, parent = row.split("\t")
            key = '"' + binding_key(child, kind) + '"'
            if kind != "Control" or key in claims:
                raise ValueError(f"Bad live UI owner entry {child}")
            claims[key] = (child, parent)
        if row.startswith("LiveControl48\t"):
            _, kind, child, parent, native = row.split("\t")
            key = '"' + binding_key(child, kind) + '"'
            if kind != "Control" or key in raw or not re.fullmatch("c_triggerControlType(Button|Label|CheckBox|Image)", native):
                raise ValueError(f"Bad native control entry {child}")
            raw[key] = child, parent, native
    for key, (child, parent, _) in raw.items():
        if claims.get(key) != (child, parent):
            raise ValueError(f"Unmatched native control {child}")
    if not claims:
        return 0
    phases = {"UMS_AutoCheckFields": "true", "UMS_AutoSave": "true", "UMS_AutoPrepareFields": "false"}
    seen = Counter()
    operations = {"UMS_AutoCheckFields": ["CheckRaw"], "UMS_AutoSave": ["SaveRaw"],
                  "UMS_AutoPrepareFields": ["CheckRaw", "PrepareRaw"]}
    order = {}
    words = [token.text for token in stream]
    for i, fn in enumerate(words):
        if fn not in phases or words[i+1:i+2] != ["("]:
            continue
        brace = ends[i+1]+1
        if words[brace] != "{":
            continue
        key = None
        for j in range(brace+1, ends[brace]):
            if words[j].startswith('"A') and words[j-1] == "=":
                key = words[j]
            if words[j] in {"UMSF48_CheckRaw", "UMSF48_SaveRaw", "UMSF48_PrepareRaw"}:
                if key not in raw or words[j+1] != "(":
                    raise ValueError(f"Unreported native control in {fn}")
                child, parent, native = raw[key]
                op = words[j].removeprefix("UMSF48_")
                suffix = "," + phases[fn] if op == "CheckRaw" else ""
                args = _join(words[j+2:ends[j+1]])
                if args != f"k,{child},{parent},{native}{suffix}" or seen[fn,key] != 1:
                    raise ValueError(f"Wrong native control check for {child} in {fn}")
                if op == "PrepareRaw":
                    _verify_destination(words, ends, j, child)
                order.setdefault((fn,key), []).append(op)
            if words[j] != "UMSF48_LiveOwner":
                continue
            if key not in claims or words[j+1] != "(":
                raise ValueError(f"Unreported live UI check in {fn}")
            child, parent = claims[key]
            args = _join(words[j+2:ends[j+1]])
            if args != f"k,{child},{parent},{phases[fn]}":
                raise ValueError(f"Wrong live UI check for {child} in {fn}")
            seen[fn, key] += 1
    for fn in phases:
        for key, (child, _) in claims.items():
            if key in raw and order.get((fn, key)) != operations[fn]:
                raise ValueError(f"Missing or reordered native control operations for {child} in {fn}")
            if seen[fn, key] != 1:
                raise ValueError(f"Missing or duplicate live UI check for {child} in {fn}")
    return len(claims)
