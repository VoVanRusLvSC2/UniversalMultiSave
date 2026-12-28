"""Bind only complete, exclusive two-handle image constructors."""
from ..analysis.ui_factory import image_builders
from ..presentation import binding_key
from ..templates import galaxy


PAIR_PENDING = "Paired image. Vacancy, layout and mapped seat properties checked. Displaced instances unverified."


def extend_builders(source, builders):
    pairs={}
    for path, recipe in image_builders(source,pairs).items():
        if path in builders:
            # Two unrelated helpers cannot establish the last creator.
            del builders[path]
            pairs.pop(path,None)
        else:
            builders[path]=recipe
    return pairs


def bind(pairs, rows, blocked, includes, report, checks):
    active={}
    fields={path:(kind,dims) for path,kind,dims in rows}
    for owner,child in sorted(pairs.items()):
        if owner not in fields or child not in fields:
            continue
        if any(path in blocked or path.split("[")[0].split(".")[0] in includes
               for path in (owner,child)):
            continue
        kind,dims=fields[owner]
        if kind!="Dialog" or len(dims)>1 or fields[child]!=("Control",dims):
            continue
        if bool(dims)!=("[i0]" in owner) or bool(dims)!=("[i0]" in child):
            continue
        active[owner]=child
        report.append(f"ImagePair\t{owner}\t{child}\tExclusive factory, parent and child checked before retirement")
        if dims:
            checks.append(f"    i0=0; while (i0<{dims[0][1]}) {{")
        key=binding_key(owner,"Dialog")
        suffix='+"_"+IntToString(i0)' if dims else ''
        checks.append(f'    k="{key}"{suffix};')
        checks.append(galaxy("ImagePairCheck").rstrip())
        image=binding_key(child,"Control")
        checks.append(f'    if (!UMSF50_PairSurface(k,"{image}"{suffix},0,0,true)) {{ return false; }}')
        if dims:
            checks.append("    i0+=1; }")
    if active:
        members=set(active.values()) | set(active)
        for i,row in enumerate(report):
            parts=row.split("\t",3)
            if len(parts)==4 and parts[0]=="Partial" and parts[2] in members and parts[1] in ("Dialog","Control"):
                report[i]="\t".join((*parts[:3],PAIR_PENDING))
    return active


def emit(owner, child, value, conflicts, save):
    target=("@global@" if child.split("[")[0].split(".")[0] in conflicts else "")+child
    index="i0" if "[i0]" in owner else ""
    identity='"'+binding_key(child,"Control")+'"'+('+"_"+IntToString(i0)' if index else '')
    factory="UMSX_UI"+binding_key(owner,"Dialog")+"("+index+")"
    source=galaxy("ImagePairCapture" if save else "ImagePairPrepare")
    return (source.strip().replace("@panel",value).replace("@childKey",identity)
            .replace("@child",target).replace("@factory",factory))


def surfaces(lines):
    for template, marker in (("WindowGraph49","bool UMSF49_WindowRecord("),
                             ("GraphControl49","bool UMSF49_SeatRecord("),
                             ("BuilderSurface50","bool UMSF50_BuilderSurface(")):
        if not any(marker in line for line in lines):
            lines.append(galaxy(template))
    lines.append(galaxy("ImagePairSurface50"))


def readback(owner, child, value, conflicts):
    target=("@global@" if child.split("[")[0].split(".")[0] in conflicts else "")+child
    suffix='+"_"+IntToString(i0)' if "[i0]" in owner else ""
    key=binding_key(child,"Control")
    return f'if (!UMSF50_PairSurface(k,"{key}"{suffix},{value},{target},false)) {{ return; }}'
