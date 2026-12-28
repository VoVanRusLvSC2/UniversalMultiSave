"""Rebuild shared buttons after a separately projected per-seat control."""
from collections import Counter

from ..analysis.object_registry import ObjectRegistry
from ..native import core


def bind(tree, shared, recipes, graph, builders, startup, excluded, report, lines, rows):
    groups = tree.get("attachedButtons", ())
    if not groups or not tree.get("sharedStartup"):
        return
    facts = tree["widgets"]
    if facts.get("unknownRetirement",facts["all"]) or facts.get("opaqueRetirement"):
        return
    registry = ObjectRegistry(facts)
    routes = core.SharedRoutes(tree, attached=True)
    counts = Counter(name for _,items in groups for name,_ in items)
    uses = dict(tree["sharedUses"])
    dimensions = {name: str(loops[0][1]) for name,kind,loops in rows
                  if kind=="Control" and len(loops)==1}
    split = {r[2]:r[3] for r in (line.split("\t") for line in report) if r[0]=="SplitChild48"}
    supported = {line.split("\t")[2] for line in report if line.startswith("Supported\tControl\t")}
    for label, items in groups:
        anchor = label+"[i0]"
        parent = split.get(anchor)
        if (not parent or parent not in builders or parent in shared or anchor not in supported
                or label in excluded or parent in excluded or not items
                or graph.built.get(anchor)!=("c_triggerControlTypeLabel",parent,"Raw48")):
            continue
        child = registry.controls.get(label+"[]")
        window = registry.dialogs.get(parent)
        if (not child or not window or child.allocation_gap() or child.destroyed or
                len(child.sites)!=1 or list(child.sites.values())!=list(window.sites.values())):
            continue
        # Approve the complete ordered suffix or none of it. A rejected
        # sibling could otherwise be silently reordered after recreation.
        entries = []
        for name,args in items:
            path = name+"[i0]"
            if (counts[name]!=1 or path in recipes or shared.get(path)!="Control" or
                    path not in dimensions or dimensions[path]!=dimensions.get(anchor) or
                    not registry.broadcast_owner(name,parent,"c_triggerControlTypeButton",startup,excluded)):
                break
            route = routes.attached(name, uses.get(name, []))
            if not route:
                break
            entries.append((path,args,route))
        else:
            for path,args,(fn,trigger,local) in entries:
                recipes[path] = core.attached_button(path, parent, entries[0][0], args)
                recipes.attached[path] = (parent,anchor)
                recipes.buttons.add(path)
                recipes.broadcast_buttons.add(path)
                recipes.owner_checks.add(path)
                lines.append(recipes[path][0])
                for i,row in enumerate(report):
                    if row.startswith(f"SharedUI\tControl\t{path}\t"):
                        report[i]=row.replace("Requires live handle.", "Static constructor available.")
                    if row.startswith(f"Partial\tControl\t{path}\t"):
                        report[i]=(f"Supported\tControl\t{path}\tShared stock button. Ordered owner, seat mask, "
                                   "journal and click routes checked. Text by presence. Fade timing approximate.")
                report.extend([f"SharedFactory\tControl\t{path}\t{parent}\tUMSX_libNtve_gf_CreateDialogItemButton",
                               f"SharedOwnerCheck\tControl\t{path}\t{parent}",
                               f"AttachedButton50\tControl\t{path}\t{parent}\t{anchor}\t{local or '-'}",
                               f"SharedButton49\tControl\t{path}\t{parent}\t{fn}\t{trigger}"])
                if local:
                    target = path.removesuffix("[i0]")+"[EventPlayer()]"
                    report.append(f"LocalClick49\tControl\t{path}\t{trigger}\t{fn}\t{target}\t1\t{local}")
