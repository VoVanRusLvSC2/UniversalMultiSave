"""Audit indexed handoffs against the final executable, including their keys."""
from collections import Counter
import re

from ..presentation import binding_key


def verify_displaced(words, ends, rows, raw):
    counts = {}
    for row in rows:
        if not row.startswith("Displaced48\t"):
            continue
        _, kind, path, parent, sites = row.split("\t")
        key = '"' + binding_key(path, kind) + '"'
        if (kind != "Control" or key in counts or not sites.isdecimal() or int(sites) < 2
                or raw.get(key) != (path, parent, "c_triggerControlTypeButton")
                or not path.endswith("[i0]")):
            raise ValueError(f"Bad displaced family {path}")
        counts[key] = int(sites)
    found = Counter()
    for i, word in enumerate(words):
        if word != "UMSF48_Handoff" or words[i+1:i+2] != ["("] or words[i-1] == "int":
            continue
        key = words[i+2]
        if key not in counts or i < 5 or words[i-1] != "=":
            raise ValueError("Unreported displaced control")
        cursor = words[i-3]
        # Check the producing call as well as the getter. A valid key on an
        # assignment following a different dialog still loses the original UI.
        opening = ends.get(i-7, -1)
        owner = raw[key][1].replace("[i0]", "[" + cursor + "]")
        if (opening < 1 or words[i-7:i-5] != [")", ";"]
                or words[opening-1] not in {"libNtve_gf_CreateDialogItemButton", "UMSX_libNtve_gf_CreateDialogItemButton"}
                or not "".join(words[opening+1:i-7]).startswith(owner + ",")):
            raise ValueError(f"Wrong displaced button producer for {owner}")
        dst = raw[key][0][:-4] + "[" + cursor + "]"
        expected = key + '+"_"+IntToString(' + cursor + '),' + dst + ',DialogControlLastCreated()'
        if (not cursor.isidentifier() or "".join(words[i-5:i-1]) != dst
                or "".join(words[i+2:ends[i+1]]) != expected):
            raise ValueError(f"Wrong displaced control assignment {dst}")
        found[key] += 1
    if found != Counter(counts):
        raise ValueError("Missing or repeated displaced control assignment")
    if not counts:
        return
    phases = {"UMS_AutoCheckFields": "UMSF48_CheckDisplaced", "UMS_AutoSave": "UMSF48_DisplacedIO",
              "UMS_AutoPrepareFields": "UMSF48_DisplacedIO", "UMSX_Prepare": "UMSF48_CheckPreviousLayout"}
    routes = Counter()
    for pos, fn in enumerate(words):
        if fn not in phases or words[pos+1:pos+2] != ["("]:
            continue
        brace = ends[pos+1]+1
        if words[brace] != "{":
            continue
        key = None
        for j in range(brace+1, ends[brace]):
            if words[j].startswith('"A') and words[j-1] == "=":
                key = words[j]
            if words[j] not in phases.values():
                continue
            if key not in counts or words[j] != phases[fn]:
                raise ValueError(f"Unexpected displaced control route in {fn}")
            _, parent, kind = raw[key]
            expected = "k"
            if fn != "UMSX_Prepare":
                flag = "false" if fn == "UMS_AutoPrepareFields" else "true"
                expected += f",{parent},{kind},{flag}"
            args = re.sub(r"\bumsLocal_(k|i\d+)_*\b", r"\1", "".join(words[j+2:ends[j+1]]))
            if args != expected:
                raise ValueError(f"Wrong displaced control arguments in {fn}")
            routes[fn,key] += 1
    if any(routes[fn,key] != 1 for fn in phases for key in counts):
        raise ValueError("Missing or repeated displaced control route")
