"""Prove complete startup families with simultaneous scalar and loop publications."""
from collections import Counter, defaultdict
import json

from ..parser.lexer import tokens
from ..presentation import binding_key
from .window_art import _fingerprint


def _matches(parent, slots, rows):
    controls = [r.split("\t") for r in rows if r.startswith("BuilderControl49\tControl\t")]
    bound = {r[2]:r[4:6] for r in controls if r[3]==parent}
    if Counter(r[2] for r in controls if r[3]==parent)!=Counter(field for field in bound):
        return False
    types = defaultdict(dict)
    for field, start, stop, kind in slots:
        if field not in bound or not 0<=start<=stop<512:
            return False
        for cell in range(start, stop+1):
            if cell in types[field]:
                return False
            types[field][cell] = kind
    if bound.keys()!=types.keys():
        return False
    for field, cells in types.items():
        native, mode = bound[field]
        if mode not in ("Child","Raw48") or sorted(cells)!=list(range(len(cells))):
            return False
        if "[i0]" not in field and len(cells)!=1:
            return False
        if set(cells.values())=={native}:
            continue
        if not native.startswith("UMSF48_Cell") or mode!="Raw48":
            return False
        ranges = [r.split("\t")[3:] for r in rows if r.startswith(f"CellRange48\tControl\t{field}\t")]
        if ranges!=[[str(a),str(b),kind] for f,a,b,kind in slots if f==field]:
            return False
    return bool(bound)


def candidates(facts, graph, builders, supported, report, rows):
    from ..compiler.dialogs import guarded_recipe
    sizes = {p:int(d[0][1]) if len(d)==1 and str(d[0][1]).isdecimal() else 0
             for p,k,d in rows if k=="Control" and d}
    for parent, slots, recipe in facts.get("boundedRosters", ()):
        if parent not in builders or "[" in parent or parent in graph.windows or parent in graph.private_windows:
            continue
        origins = [o for p,k,o in facts["widgetOwners"] if p==parent and k=="Dialog"]
        if len(origins)!=1 or not origins[0].startswith("#"):
            continue
        owners = {parent, origins[0]}
        if any(r[0] in owners for r in facts.get("unboundChildren", ())):
            continue
        if (parent not in facts.get("closedNamed", ()) and
                any(p==parent and calls for p,_,_,calls,_ in facts["windowEffects"])):
            continue
        children = [p for p,k,o in facts["widgetOwners"] if k=="Control" and o in owners]
        if Counter(children)!=Counter(p.replace("[i0]","[]") for p,*_ in slots):
            continue
        members = list(dict.fromkeys(p for p,*_ in slots))
        if not set(members)<=supported or not _matches(parent, slots, report):
            continue
        if any(graph.built.get(p, (None,None))[1]!=parent for p in members):
            continue
        if any(max(b for f,_,b,_ in slots if f==p)>=sizes.get(p,0)
               for p in members if "[i0]" in p):
            continue
        # Compare tokens after the same fade instrumentation as dialog projection.
        original = [t.text for t in tokens("\n".join(recipe))]
        for i, word in enumerate(original[:-1]):
            if word=="DialogControlFadeTransparency" and original[i+1]=="(":
                original[i]="UMSX_Fade"
        if original!=[t.text for t in tokens(builders[parent])]:
            continue
        code = guarded_recipe(builders[parent], binding_key(parent,"Dialog"))
        digest = _fingerprint([t.text for t in tokens(code)])
        widths = {p:sizes[p] for p in members if "[i0]" in p}
        yield parent, (members,json.dumps(slots,separators=(",",":")),digest,json.dumps(widths,separators=(",",":")))


def verify(parent, record, csv, body, rows, packed):
    from .builder_surfaces import _recipe_matches
    _, role, owner, raw, digest, _ = record.split("\t")
    slots = json.loads(raw)
    if (role!="Dialog" or owner!=parent or list(dict.fromkeys(p for p,*_ in slots))!=csv.split(",")
            or not _matches(parent,slots,rows) or not _recipe_matches(body,digest,packed)):
        raise ValueError("Changed bounded window family "+parent)


def guards(record, rows):
    """Match the bank inventory to actual publications, including unused tail cells."""
    from ..templates import galaxy
    _, _, parent, raw, _, sizes = record.split("\t")
    slots = json.loads(raw)
    widths = json.loads(sizes)
    storage = {r[2]:r[5] for r in (line.split("\t") for line in rows)
               if r[0]=="BuilderControl49" and r[3]==parent}
    high = {}
    blocks = []
    for field, a, b, native in slots:
        high[field] = max(b+1,high.get(field,0))
        expected = native+"+2" if storage[field]=="Raw48" else "2"
        blocks.append((field,a,b,expected))
    if set(widths)!={p for p in high if "[i0]" in p}:
        raise ValueError("Incomplete startup dimensions "+parent)
    for field, width in widths.items():
        if not isinstance(width,int) or width<high[field]:
            raise ValueError("Invalid startup width "+field)
        if width>high[field]:
            blocks.append((field,high[field],width-1,"1"))
    template = galaxy("BoundedCell50").strip()
    for field, a, b, expected in blocks:
        key = '"'+binding_key(field,"Control")+'"'
        if field in widths:
            key += '+"_"+IntToString(i0)'
        block = template.replace("@address",key).replace("@marker",storage[field]).replace("@expected",expected)
        if field in widths:
            block = f"i0={a}; while (i0<={b}) {{\n{block}\n    i0+=1;\n}}"
        yield block
