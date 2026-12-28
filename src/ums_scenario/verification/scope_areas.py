"""Validate each whole-map domain and each array dimension in the actual script."""
from .packed_tokens import matching_names
from collections import Counter
import re

from .shape_families import matches
from ..compiler.scope_areas import render
from ..presentation import binding_key


def verify_scopes(stream, ends, rows):
    plans = [row.split("\t") for row in rows if row.startswith("ScopeRegion50\t")]
    claimed = Counter(row.split("\t")[2] for row in rows
                      if row.startswith("Supported\tregion\t") and "\tRead-only map scope." in row)
    if claimed != Counter(r[2] for r in plans) or any(v!=1 for v in claimed.values()):
        raise ValueError("Missing or repeated scope entries")
    if not plans:
        if matching_names(stream, "UMSF50_ScopeSave"):
            raise ValueError("Orphan scope transfer")
        return
    local = re.compile(r"^umsLocal_(k|i\d+)_*$")
    words = [local.sub(r"\1", t.text) if t.text.startswith("umsLocal_") else t.text for t in stream]
    bodies, slots = {}, {}
    for i, word in enumerate(words):
        if word in ("UMS_AutoSave", "UMS_AutoCheckFields", "UMS_AutoRestore") and words[i+1]=="(":
            left = ends[i+1]+1
            if words[left]=="{":
                if word in bodies:
                    raise ValueError(f"Duplicate scope phase {word}")
                bodies[word] = left, ends[left]
        if word.startswith("UMSF50_Scope"):
            slots.setdefault(word,[]).append(i)
    for _, kind, name, domain, sizes in plans:
        key = binding_key(name, kind)
        anchor = "UMSF50_ScopeDomain"+key
        if kind!="region" or anchor not in slots or not matches(words,slots[anchor][0],anchor,render(name,domain)):
            raise ValueError(f"Unverified whole-map domain {name}")
        dims = [] if sizes=="-" else list(map(int,sizes.split(",")))
        labels = [f"i{i}" for i in range(len(dims))]
        if any(n<1 for n in dims) or re.findall(r"\[(\w+)\]", name) != labels:
            raise ValueError(f"Bad whole-map dimensions {name}")
        prefix = "".join(f"{i}=0;while({i}<{n}){{" for i,n in zip(labels,dims))
        prefix += f'k="{key}"'+"".join(f'+"_"+IntToString({i})' for i in labels)+";"
        suffix = "".join(f"{i}+=1;}}" for i in reversed(labels))
        checks = (
            ("UMS_AutoSave", "Save", f"UMSF50_ScopeSave{key}(k,{name});"),
            ("UMS_AutoRestore", "Load", f"{name}=UMSF50_ScopeLoad{key}(k,{name});"),
            ("UMS_AutoCheckFields", "Check", f'if (!UMSF50_ScopeCheck{key}(k)) {{ '
             'DataTableSetString(true,"UMS.Block","Invalid region reference "+k); return false; }'),
        )
        for phase, verb, stmt in checks:
            target = "UMSF50_Scope"+verb+key
            lo,hi = bodies.get(phase,(0,0))
            hits = [i for i in slots.get(target,()) if lo<i<hi]
            if (len(slots.get(target,()))!=2 or len(hits)!=1 or
                    not matches(words,hits[0],target,prefix+stmt+suffix)):
                raise ValueError(f"Invalid {phase} scope transfer {name}")
