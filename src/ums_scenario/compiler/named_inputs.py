"""Observe startup region lookups whose editor names cannot prove identity."""
from collections import defaultdict
from hashlib import sha256

from ..frontend.recovery_ast import call_sites, permanent_triggers
from ..parser.lexer import tokens
from ..templates import galaxy

EVENT = "TriggerAddEventUnitRegion"


def template(name, number, field, size):
    return (galaxy(name).replace("@id", str(number)).replace("@field", field)
            .replace("@size", str(size)))


def resolver(ids):
    row = galaxy("NamedAreaRow50").rstrip()
    return galaxy("NamedAreas50").replace("@ids", "\n".join(
        row.replace("@index", str(i)).replace("@code", str(i+2)) for i in ids))


def inventory(items):
    return sha256(repr(tuple(items)).encode()).hexdigest()


def sites(source):
    stream = list(tokens(source))
    starts = {t.start:i for i,t in enumerate(stream)}
    groups = defaultdict(list)
    for start, _, name in sorted(call_sites(source, {EVENT,"UMSX_"+EVENT}) or ()):
        i = starts[start]
        args = [t.text for t in stream[i+1:i+14]]
        if (len(args)==13 and args[0]=="(" and args[2:7]==[",","null",",","RegionFromName","("]
                and args[7].startswith('"') and args[8:10]==[")",","]
                and args[10] in ("true","false") and args[11:]==[")",";"]):
            groups[args[1]].append((args[7],args[10],stream[i+6].start,stream[i+10].start))
    return groups


def observe(original, code, runtime, libraries, scripts):
    ids = scripts.region_ids
    if not ids or len(ids)>512 or "RegionFromName" not in original or EVENT not in original:
        return code,runtime
    if any(n in unit for unit in (original,code,runtime,*libraries.values())
           for n in ("UMSN50_", "umsn50")):
        return code,runtime
    if any(n in unit for unit in libraries.values() for n in (EVENT,"RegionFromName","RegionFromId")):
        return code,runtime
    before = sites(original)
    labels = {label[1:-1] for rows in before.values() for label,*_ in rows}
    missing = labels.difference(scripts.region_names)
    if not missing:
        return code,runtime
    # Admit extra literals only in this private AST proof. Every accepted
    # listener must subsequently pass runtime identity checks, in source order.
    plans = permanent_triggers(original,region_names=sorted(labels))
    after = sites(code)
    patches, definitions = [], []
    for field,rows in sorted(before.items()):
        if field not in plans or len(rows)>80 or not any(r[0][1:-1] in missing for r in rows):
            continue
        callback,events,*extra = plans[field]
        if extra or events!=[EVENT]*len(rows) or any(
                n in unit for unit in libraries.values() for n in (field,callback)):
            continue
        items = [r[:2] for r in rows]
        if items!=[r[:2] for r in after[field]]:
            continue
        number = len(definitions)+1
        definitions.append(template("NamedInput50",number,field,len(rows)))
        scripts.named_inputs[field] = number,callback,len(rows),inventory(items)
        for _,_,start,end in after[field]:
            patches.append((start,end,f"UMSN50_Read{number}({field},{code[start:end]})"))
    if not definitions:
        return code,runtime
    for start,end,value in sorted(patches,reverse=True):
        code = code[:start]+value+code[end:]
    return code,resolver(ids)+"".join(definitions)+runtime
