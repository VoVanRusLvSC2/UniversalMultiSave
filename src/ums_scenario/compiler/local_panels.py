"""Bind a suspended window local to a control that survives for the whole match."""
from collections import Counter
import re

from ..presentation import binding_key
from ..templates import galaxy


def certify(scripts, rows, persistent, fixed, report, checks, lines, producers):
    candidates = scripts.local_panels[:]
    scripts.local_panels.clear()
    if not candidates or scripts.include_names.intersection({
            "DialogDestroy", "DialogControlDestroy", "DialogDestroyAll", "DialogControlDestroyAll"}):
        return ()
    sizes = {path: int(dims[0][1]) for path, kind, dims in rows
             if kind=="Control" and len(dims)==1 and str(dims[0][1]).isdigit()}
    counts = Counter(entry[0] for entry in persistent.values())
    for trigger,callback,local,base,slot,kind,groups in candidates:
        path=base+"[i0]"
        owners=[n for n,(name,_) in scripts.staged_bindings.items() if name==trigger]
        if (len(owners)!=1 or fixed.get(trigger)!=callback or counts[callback]!=1
                or persistent.get(trigger,(None,()))[1]!=["TriggerAddEventMapInit"]
                or scripts.include_names.intersection((trigger,callback,base))
                or int(slot)>=sizes.get(path,0)
                or f"Partial\tControl\t{path}\tExisting control" not in report):
            continue
        owner=owners[0]
        child=f"{base}[{slot}]"
        if (groups and groups.get(base,{}).get(slot)==kind
                and all(field not in producers and field not in scripts.include_names
                        and 0<len(slots)<=32 and sizes.get(field+"[i0]",0)<=64
                        and all(int(i)<sizes.get(field+"[i0]",0) for i in slots)
                        and report.count(f"Partial\tControl\t{field}[i0]\tExisting control")==1
                        for field,slots in groups.items())):
            for field,slots in groups.items():
                producers[field]=(callback,trigger,slots,child)
        key=binding_key(child,"Dialog")
        scripts.local_panels.append((owner,local,child,kind,key))
        lines.append(galaxy("LocalPanel").replace("@key",key).replace("@child",child).replace("@kind",kind))
        checks.append(f'        if (!UMSF47_Panel{key}(false)) {{ return false; }}')
        report.append(f"LocalPanel\t{trigger}\t{local}\t{child}\tUMSW_Run{owner}\t{key}")
    return tuple(scripts.local_panels)


def bind(action, panels):
    if action not in ("Refresh","Save"):
        return []
    if action=="Refresh":
        return [f"    UMSF47_Panel{key}(true);" for *_,key in panels]
    return [f"    if (!UMSF47_Panel{key}(false)) {{ return; }}" for *_,key in panels]


def rebind(runtime, panels):
    """Edit only a unique compiler-generated spill reload in the confirmed owner."""
    if not panels:
        return runtime
    from ..frontend.calls import tokens, pairs
    stream=list(tokens(runtime))
    links=pairs(stream)
    names=[t.text for t in stream]
    edits=[]
    for owner,local,child,kind,key in panels:
        starts=[i+4 for i,x in enumerate(names) if x=="bool" and
                names[i+1:i+5]==[f"UMSW_Run{owner}","(",")","{"]]
        if len(starts)!=1:
            raise ValueError(f"Missing local dialog worker {owner}")
        start=starts[0]
        indices=[i for i in range(start,links[start]) if names[i]==local and
                 names[i-1] in (";","{","}") and names[i+1]=="=" and
                 re.fullmatch(r"uwDataint[0-9]+",names[i+2]) and names[i+3:i+7]==["[","uwSlot","]",";"]]
        if len(indices)!=1:
            raise ValueError(f"Missing local dialog handoff {owner} {local}")
        i=indices[0]
        edits.append((stream[i+2].start,stream[i+5].end,f"DialogControlGetDialog({child})"))
    for start,end,value in sorted(edits,reverse=True):
        runtime=runtime[:start]+value+runtime[end:]
    return runtime
