"""Check each reported dialog relation in the final emitted Galaxy."""
from collections import Counter
import re

from ..presentation import binding_key


def verify_live_owners(stream, ends, rows):
    claims = {}
    for row in rows:
        if row.startswith("LiveOwnerCheck\t"):
            _, kind, child, parent = row.split("\t")
            key = '"' + binding_key(child, kind) + '"'
            if kind != "Control" or key in claims:
                raise ValueError(f"Bad live UI owner entry {child}")
            claims[key] = (child, parent)
    if not claims:
        return 0
    phases = {"UMS_AutoCheckFields": "true", "UMS_AutoSave": "true", "UMS_AutoPrepareFields": "false"}
    seen = Counter()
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
            if words[j] != "UMSF48_LiveOwner":
                continue
            if key not in claims or words[j+1] != "(":
                raise ValueError(f"Unreported live UI check in {fn}")
            child, parent = claims[key]
            args = "".join(words[j+2:ends[j+1]])
            args = re.sub(r"\bumsLocal_(k|i\d+)_*\b", r"\1", args)
            if args != f"k,{child},{parent},{phases[fn]}":
                raise ValueError(f"Wrong live UI check for {child} in {fn}")
            seen[fn, key] += 1
    for fn in phases:
        for key, (child, _) in claims.items():
            if seen[fn, key] != 1:
                raise ValueError(f"Missing or duplicate live UI check for {child} in {fn}")
    return len(claims)
