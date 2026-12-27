"""Audit family identity, data flow and field order in the packed script."""
from collections import Counter
import hashlib
import re

from ..compiler.shape_families import MAX_CELLS, arguments
from ..parser.lexer import tokens
from ..presentation import index_table_names
from ..templates import galaxy


def verify_families(stream, ends, rows):
    claimed = Counter(row.split("\t")[2] for row in rows
                      if row.startswith("Supported\tregion\t") and "\tClosed Region" in row)
    plans = [row.split("\t") for row in rows if row.startswith("ShapeFamily50\t")]
    if not plans and not claimed:
        if any(t.text=="UMSF50_SaveArea" for t in stream):
            raise ValueError("Missing region family manifest")
        return
    if not plans or claimed != Counter(r[2] for r in plans) or any(v!=1 for v in claimed.values()):
        raise ValueError("Missing or repeated closed region family")
    save, check, restore = "UMS_AutoSave", "UMS_AutoCheckFields", "UMS_AutoRestore"
    expected = {save: [], check: [], restore: []}
    boundary = next_slot = 0
    for _, kind, name, plan in plans:
        form, base, slot, width, end = plan.split(":")
        base, slot, width, end = map(int,(base, slot, width, end))
        if (form not in {"RegionRect", "RegionCircle"} or kind!="region"
                or not name.endswith("[i0]") or width < 1 or slot != next_slot
                or not base <= slot < slot+width <= end <= MAX_CELLS):
            raise ValueError(f"Bad region range for {name}")
        if slot == boundary:
            if slot!=base or slot+width==end:
                raise ValueError(f"Incomplete alias group at {name}")
            first, boundary, constructor = base, end, form
        elif (base,end,form)!=(first,boundary,constructor):
            raise ValueError(f"Overlapping alias groups at {name}")
        next_slot+=width
        key = "A"+hashlib.sha256((name+kind).encode()).hexdigest()[:16]
        prefix = f'i0=0;while(i0<{width}){{k="{key}"+"_"+IntToString(i0);'
        args = arguments("Family50:"+plan)
        tests = {
            save: f"UMSF50_SaveArea(k,{name},{args});",
            check: (f'if (!UMSF50_CheckArea(k,{args})) {{ DataTableSetString(true,"UMS.Block",'
                    '"Invalid region reference "+k); return false; }'),
            restore: f"{name}=UMSF50_LoadArea(k,{name},{args});",
        }
        for phase, stmt in tests.items():
            expected[phase].append((slot,prefix+stmt+"i0+=1;}"))
    if next_slot!=boundary:
        raise ValueError("Truncated alias group")

    local = re.compile(r"^umsLocal_(k|i0)_*$")
    words = [local.sub(r"\1", t.text) if t.text.startswith("umsLocal_") else t.text for t in stream]
    bodies = {}
    for i, word in enumerate(words):
        if word in expected and words[i+1]=="(":
            brace=ends[i+1]+1
            if words[brace]=="{":
                if word in bodies:
                    raise ValueError(f"Duplicate {word}")
                bodies[word] = brace, ends[brace]
    if set(bodies)!=set(expected):
        raise ValueError("Incomplete region dispatchers")

    for phase, call in zip((save,check,restore),("Save","Check","Load")):
        lo, hi=bodies[phase]
        target = "UMSF50_"+call+"Area"
        indexes = [i for i in range(lo,hi) if words[i]==target]
        if len(indexes)!=len(plans) or words.count(target)!=len(plans)+1:
            raise ValueError(f"Wrong number of {target} paths")
        roster = {}
        for (slot, code), row in zip(expected[phase],plans):
            group = row[3].split(":")[1]
            for src in {code, index_table_names(code)}:
                pattern = tuple(t.text for t in tokens(src))
                offset = pattern.index(target)
                roster.setdefault((offset,len(pattern)),{})[pattern] = (group,slot)
        prior = {}
        for i in indexes:
            for (offset,width), variants in roster.items():
                hit = variants.get(tuple(words[i-offset:i-offset+width]))
                if hit:
                    break
            if not hit:
                raise ValueError(f"Bad transfer at {target}")
            group, slot = hit
            if slot <= prior.get(group,-1):
                raise ValueError(f"Out-of-order {target}")
            prior[group] = slot
    template=galaxy("ShapeFamily50").replace("@capacity",str(boundary))
    if "umsf50Areas" not in words or not matches(words, words.index("umsf50Areas"),"umsf50Areas", template):
        raise ValueError("Region family implementation mismatch")


def matches(words, index, anchor, code):
    for src in {code,index_table_names(code)}:
        pattern=[t.text for t in tokens(src)]
        start=index-pattern.index(anchor)
        if words[start:start+len(pattern)]==pattern:
            return True
    return False
