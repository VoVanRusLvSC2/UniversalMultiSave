"""Bind a suspended window local to a control that survives for the whole match."""

from ..native import core
from ..presentation import binding_key
from ..templates import galaxy


def certify(scripts, rows, initializers, report, checks, lines, producers):
    candidates = scripts.local_panels[:]
    scripts.local_panels.clear()
    if not candidates or scripts.include_names.intersection({
            "DialogDestroy", "DialogControlDestroy", "DialogDestroyAll", "DialogControlDestroyAll"}):
        return ()
    sizes = {path: int(dims[0][1]) for path, kind, dims in rows
             if kind=="Control" and len(dims)==1 and str(dims[0][1]).isdigit()}
    for trigger,callback,local,base,slot,kind,groups in candidates:
        path=base+"[i0]"
        owners=[n for n,(name,_) in scripts.staged_bindings.items() if name==trigger]
        if (len(owners)!=1 or initializers.get(trigger) != callback
                or base in scripts.include_names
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


def rebind(runtime, panels):
    """Edit only a unique compiler-generated spill reload in the confirmed owner."""
    if not panels:
        return runtime
    return core.rebind_panels(runtime, [(str(owner), local, child) for owner, local, child, *_ in panels])
