"""Cross-check typed array transfers against the compiled bank keys."""
from .packed_tokens import compact_script
import json
import re

from ..analysis.ui_graph import grid_key
from ..parser.lexer import tokens
from ..templates import galaxy
from ..presentation import index_table_names


def _history(stream, ends, rows, records):
    from ..compiler.grid_publications import prefix
    from collections import Counter
    publications = [r.split("\t") for r in rows if r.startswith("GridPublication50\t")]
    callers = sum(t.text=="UMSF50_GridClaim" for t in stream)
    if not publications:
        if callers or any(t.text=="UMSF50_GridHistory" for t in stream):
            raise ValueError("Unreported startup grid history")
        return set()
    helper = galaxy("GridHistory50")
    forms = {"".join(t.text for t in tokens(s)) for s in (helper, index_table_names(helper))}
    packed = compact_script(stream)
    if sum(packed.count(form) for form in forms)!=1 or callers!=len(publications)+2:
        raise ValueError("Invalid grid history helper or publication count")
    kinds = {path:kind for _,_,path,kind,_ in records}
    functions = {row[2] for row in publications}
    bodies = {}
    for i, t in enumerate(stream[:-2]):
        if t.text not in functions or stream[i+1].text!="(":
            continue
        start = ends[i+1]+1
        if stream[start].text=="{":
            if t.text in bodies:
                raise ValueError("Duplicate grid publisher")
            bodies[t.text] = start+1, ends[start]
    declared = Counter((path,fn,op) for _,_,path,_,meta in records if path in {r[1] for r in publications}
                       for fn,_,op in json.loads(meta)[0])
    expected = Counter()
    paths = {r[1] for r in publications}
    for _,path,fn,target,owner,panel in publications:
        panel = "" if panel=="-" else panel
        if path not in kinds or (panel and (panel not in paths or kinds[panel]!="c_triggerControlTypePanel")):
            raise ValueError("Unbound grid history "+path)
        expr = prefix(path,target,owner,panel)
        expected[fn,target+"="+expr+"DialogControlLastCreated());",path,owner,bool(panel)]+=1
    # Match the actual adjacent constructor, including its owner, in the
    # declaring function. A valid receipt copied to a sibling is not enough.
    for fn,(lo,hi) in bodies.items():
        for i in range(lo,hi):
            if stream[i].text!="UMSF50_GridClaim":
                continue
            j=i-1
            while j>lo and stream[j].text!=";":
                j-=1
            if j<=lo or stream[j-1].text!=")":
                raise ValueError("Missing grid constructor")
            start = ends[j-1]
            maker = stream[start-1].text.removeprefix("UMSX_")
            args = "".join(t.text for t in stream[start+1:j-1])
            actual = "".join(t.text for t in stream[j+1:ends[i+1]+2])
            for key in expected:
                scope,claim,path,owner,panel = key
                if scope!=fn or actual!=claim or not expected[key]:
                    continue
                if maker=="libNtve_gf_CreateDialogItemButton":
                    valid = not panel and args.startswith(owner+",") and kinds[path]=="c_triggerControlTypeButton"
                else:
                    valid = maker==("DialogControlCreateInPanel" if panel else "DialogControlCreate")
                    valid = valid and args==owner+","+kinds[path]
                if not valid or not declared[path,fn,maker]:
                    raise ValueError("Changed grid constructor "+path)
                declared[path,fn,maker]-=1
                expected[key]-=1
                break
            else:
                raise ValueError("Changed grid publication target")
    if any(expected.values()) or any(declared.values()):
        raise ValueError("Incomplete grid publications")
    return paths


def verify(stream, ends, rows, grids):
    records = [r.split("\t") for r in rows if r.startswith("StartupGrid50\t")]
    history = _history(stream, ends, rows, records)
    count = sum(t.text=="UMSF50_GridCell" for t in stream)
    if not records and not count:
        return
    if not records or count!=1+3*(len(records)-len(history))+2*bool(history):
        raise ValueError("Incomplete startup grid inventory")
    helper = galaxy("StartupGrid50")
    forms = {"".join(t.text for t in tokens(s)) for s in (helper, index_table_names(helper))}
    packed = compact_script(stream)
    if sum(packed.count(form) for form in forms)!=1:
        raise ValueError("Changed startup grid validator")
    phases = ("UMS_AutoSave","UMS_AutoCheckFields","UMSX_Prepare","UMS_AutoPrepareFields")
    bodies = {}
    local = re.compile(r"^umsLocal_(k|i[0-9]+)_*$")
    for i, t in enumerate(stream[:-2]):
        if t.text not in phases or stream[i+1].text!="(":
            continue
        start = ends[i+1]+1
        if stream[start].text=="{":
            if t.text in bodies:
                raise ValueError("Repeated startup grid phase")
            bodies[t.text] = "".join(local.sub(r"\1", x.text) for x in stream[start+1:ends[start]])
    seen = set()
    for _,category,path,kind,_ in records:
        if category!="Control" or path not in grids or path in seen:
            raise ValueError("Unknown startup grid "+path)
        seen.add(path)
        key = grid_key(path)
        helper = "UMSF50_GridHistory" if path in history else "UMSF50_GridCell"
        for phase,name in enumerate(phases):
            if phase==3 and path not in history:
                continue
            result = "returnfalse;" if phase in (1,2) else "return;"
            guard = f"k={key};if(!{helper}(k,{path},{kind},{phase})){{{result}}}"
            if not phase:
                guard+=f"if({path}>0){{UMSL_Grid(k,{path},true);}}"
            if bodies.get(name,"").count(guard)!=1:
                raise ValueError("Invalid startup grid phase "+name+" "+path)
