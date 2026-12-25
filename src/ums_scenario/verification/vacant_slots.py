"""Check sparse UI families against literal factory coordinates in a packed map."""
import re
from collections import defaultdict

from ..presentation import binding_key


def verify_vacant_slots(stream, rows):
    slots = defaultdict(set)
    vacant = {}
    for row in rows:
        kind, _, payload = row.partition("\t")
        if kind not in {"VacantSlot48", "ScalarWidgetFactory"}:
            continue
        category, path, detail = payload.split("\t", 2)
        if kind == "VacantSlot48":
            if path in vacant or not path.endswith("[i0]"):
                raise ValueError(f"Invalid vacant UI family {path}")
            vacant[path] = (category, detail)
        elif match := re.fullmatch(r"(.+)\[(\d+)\]", path):
            slots[category, match[1]+"[i0]"].add(int(match[2]))
    if not vacant:
        return 0
    # Match only windows around the relevant key literals. Large maps can
    # contain millions of unrelated tokens and several split save workers.
    routes = defaultdict(list)
    keys = {'"'+binding_key(path, category)+'"' for path,(category,_) in vacant.items()}
    local = re.compile(r"^umsLocal_(k|i0)_*$")
    window = 64 + 4 * max(map(len, slots.values()), default=0)
    for pos, token in enumerate(stream):
        if token.text in keys:
            routes[token.text].append("".join(local.sub(r"\1", t.text)
                                              for t in stream[pos:pos+window]))
    for path, (category, detail) in vacant.items():
        guard = "&&".join(f"i0!={n}" for n in sorted(slots[category,path]))
        if not guard or guard != detail.replace(" ", ""):
            raise ValueError(f"Wrong excluded UI coordinates {path}")
        key = '"'+binding_key(path, category)+'"'
        prefix = key+'+"_"+IntToString(i0);'
        patterns = (
            f'if({guard}){{if({path}!=0){{DataTableSetString(true,"UMS.Block",'
            '"Unexpected UI reference "+k);return;}UMS_SaveBool(k+"UILive",false);}',
            f'if({guard}){{{path}=0;}}',
            f'if(({guard})&&!UMSL48_VacantRecord(k)){{DataTableSetString(true,"UMS.Block",'
            '"Invalid vacant UI slot "+k);returnfalse;}',
        )
        for pattern in patterns:
            if sum(route.startswith(prefix+pattern) for route in routes[key]) != 1:
                raise ValueError(f"Missing or duplicated vacant UI route {path}")
    return len(vacant)
