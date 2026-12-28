"""Attach raw labels published to the active players of a startup dialog."""
from .ui_candidates import Origin, slots as candidate_slots
from ..presentation import binding_key
from ..templates import galaxy
from .shared_ui import Families


def _factory(key, parent, setters):
    scan = galaxy("SharedUIParent").replace("@count","1").replace("@handle[slot]",parent)
    body = (galaxy("SharedUIFactory").replace("@key",key).replace("@parent",scan.rstrip())
            .replace("@verify",galaxy("SharedUIVerify").rstrip())
            .replace("@setters","\n".join(f"        UMSX_{fn}(id,{','.join(args)});" for fn,args in setters))
            .replace("@create","UMSX_DialogControlCreate(owner,c_triggerControlTypeLabel)"))
    return body + galaxy("SharedUIOwner").replace("@key",key).replace("@count","1").replace("@handle",parent)


def dispatched(tree, startup, permanent, excluded):
    """Propagate only through unique unsubscribed callbacks with an acyclic root."""
    edges = [(fn, caller) for handle,fn,caller in tree.get("startupEdges", ())
             if handle not in excluded and fn not in excluded and caller not in excluded
             and permanent.get(handle) == fn]
    proven = {fn for fn,caller in edges if not caller and fn in startup}
    while True:
        extra = {fn for fn,caller in edges if caller in proven and fn not in startup} - proven
        if not extra:
            return proven
        proven.update(extra)


def bind(tree, shared, recipes, builders, children, rows, report, startup, excluded, source="", projections=None):
    groups = tree.get("activeCaptions")
    if not groups or not tree.get("sharedStartup"):
        return recipes
    facts = tree["widgets"]
    if facts.get("unknownRetirement",facts["all"]) or facts.get("opaqueRetirement"):
        return recipes
    from .dialogs import retains_dialog
    retained = bool(source and "UMSL47_HideDialog" not in excluded and retains_dialog(source, tree))
    windows = {name:(count,writes,escape) for name,count,writes,_,escape in facts["windowEffects"]}
    sizes = {path:int(dims[0][1]) for path,kind,dims in rows
             if kind=="Control" and len(dims)==1 and str(dims[0][1]).isdigit()}
    pending = candidate_slots(report, Origin.BUILDER)
    for parent,anchor,fn,suffix,labels in groups:
        paths = [name+"[i0]" for name,_ in labels]
        count,writes,escape = windows.get(parent,(0,(),()))
        tail = "\n    ".join(suffix)
        if retained and escape==["UMSL47_HideDialog"]:
            escape=[]
        if (fn not in startup or parent not in builders or parent in shared or parent in excluded or
                count!=1 or escape or set(writes)-{"DialogSetVisible","DialogSetImageVisible"} or
                children.get(anchor,(None,))[0]!=parent or not builders[parent].rstrip().endswith(tail) or
                parent not in pending or
                len(set(sizes.get(p,0) for p in paths))!=1 or not 2<=sizes.get(paths[0],0)<=30 or
                any(path in shared or path.removesuffix("[i0]") in excluded or
                    f"Partial\tControl\t{path}\tExisting control" not in report for path in paths)):
            continue
        if not recipes:
            recipes=Families()
        # The projection stops at the loop. Move the entire trailing label
        # into its own factory so a cold load cannot create an orphan copy.
        previous = builders[parent]
        builders[parent] = previous.rstrip()[:-len(tail)].rstrip()
        # The source interval still covers the removed label. Only allocations
        # outside it are eligible for independent replay. Drop any alternative
        # trim operation based on the old suffix, which would reintroduce it.
        if projections is not None:
            site = projections.get(parent)
            if site and site[0] == previous:
                projections[parent] = (builders[parent], site[1], site[2])
        owner=binding_key(parent,"Dialog")
        for path,(_,setters) in zip(paths,labels):
            key=binding_key(path,"Control")
            dependency=f' || ((mask>0)!=UMS_LoadBool("{owner}Live"))'
            if path!=paths[0]:
                dependency+=f' || mask+1!=UMS_LoadInt("{binding_key(paths[0],"Control")}Slots47")'
            shared[path]="Control"
            recipes[path]=_factory(key,parent,setters),dependency,0
            recipes.attached[path]=(parent,anchor)
            recipes.active_captions.add(path)
            recipes.seat_captions.add(path)
            recipes.owner_checks.add(path)
            report.extend([f"SharedUI\tControl\t{path}\tActive seat aliases. Static constructor available.",
                           f"SharedFactory\tControl\t{path}\t{parent}\tUMSX_DialogControlCreate",
                           f"SharedOwnerCheck\tControl\t{path}\t{parent}",
                           f"ActiveCaption50\tControl\t{path}\t{parent}\t{anchor}\t{sizes[path]}",
                           f"SharedSeatCaption50\tControl\t{path}\t{parent}"])
    return recipes
