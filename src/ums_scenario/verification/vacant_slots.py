"""Check gaps against the union of rebuilt and live-only literal cells."""
import re
from collections import defaultdict

from .key_windows import key_windows

from ..presentation import binding_key


def verify_vacant_slots(stream, rows):
    slots = defaultdict(set)
    vacant = {}
    observed = set()
    stamped = set()
    for row in rows:
        kind, _, payload = row.partition("\t")
        if kind not in {"VacantSlot48", "ScalarWidgetFactory", "ObservedCell48", "DirectClaim48"}:
            continue
        category, path, detail = payload.split("\t", 2)
        if kind == "DirectClaim48":
            stamped.add((category,path))
            continue
        if kind == "VacantSlot48":
            if path in vacant or not path.endswith("[i0]"):
                raise ValueError(f"Invalid vacant UI family {path}")
            vacant[path] = (category, detail)
        elif match := re.fullmatch(r"(.+)\[(\d+)\]", path):
            indices = slots[category, match[1]+"[i0]"]
            if int(match[2]) in indices:
                raise ValueError(f"Duplicate literal UI route {path}")
            indices.add(int(match[2]))
            if kind == "ObservedCell48":
                observed.add((category,path))
    if observed - stamped:
        raise ValueError(f"Missing live-only UI claims {sorted(observed - stamped)}")
    if not vacant:
        return 0
    keys = {'"'+binding_key(path, category)+'"' for path,(category,_) in vacant.items()}
    window = 64 + 4 * max(map(len, slots.values()), default=0)
    routes = key_windows(stream, keys, window)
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
