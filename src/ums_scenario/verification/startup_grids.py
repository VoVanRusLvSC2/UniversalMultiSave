"""Cross-check typed array transfers against the compiled bank keys."""
import re

from ..analysis.ui_graph import grid_key
from ..parser.lexer import tokens
from ..templates import galaxy
from ..presentation import index_table_names


def verify(stream, ends, rows, grids):
    records = [r.split("\t") for r in rows if r.startswith("StartupGrid50\t")]
    count = sum(t.text=="UMSF50_GridCell" for t in stream)
    if not records and not count:
        return
    if not records or count!=1+3*len(records):
        raise ValueError("Incomplete startup grid inventory")
    helper = galaxy("StartupGrid50")
    forms = {"".join(t.text for t in tokens(s)) for s in (helper, index_table_names(helper))}
    packed = "".join(t.text for t in stream)
    if sum(packed.count(form) for form in forms)!=1:
        raise ValueError("Changed startup grid validator")
    phases = ("UMS_AutoSave","UMS_AutoCheckFields","UMSX_Prepare")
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
        for phase,name in enumerate(phases):
            result = "returnfalse;" if phase else "return;"
            guard = f"k={key};if(!UMSF50_GridCell(k,{path},{kind},{phase})){{{result}}}"
            if not phase:
                guard+=f"if({path}>0){{UMSL_Grid(k,{path},true);}}"
            if bodies.get(name,"").count(guard)!=1:
                raise ValueError("Invalid startup grid phase "+name+" "+path)
