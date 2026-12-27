"""Rebuild shared buttons after a separately projected per-seat control."""
from collections import Counter

from ..analysis.object_registry import ObjectRegistry
from ..presentation import binding_key
from ..templates import galaxy
from .shared_ui import wildcard_route


def _click(tree, name, uses):
    allowed = {"initialize", "DialogControlSetVisible", "DialogControlSetEnabled",
               "DialogControlFadeTransparency", "libNtve_gf_SetDialogItemText",
               "libNtve_gf_SetDialogItemTooltip", "checkedRoute", "comparison"}
    if set(uses) - allowed or "checkedRoute" not in uses:
        return
    route = wildcard_route(tree, name, "Click")
    if not route:
        return
    callback, handle = route
    tests = [row[1:] for row in tree.get("sharedComparisons", ()) if row[0]==name]
    if not tests:
        return None if "comparison" in uses else (callback, handle, "")
    if len(tests)!=1:
        return
    fn, local, op, seat = tests[0]
    target = name+"[EventPlayer()]"
    aliases = [alias for owner, ref, alias in tree["widgets"]["localClicks"]
               if owner==callback and ref==target]
    if fn==callback and op=="==" and seat=="EventPlayer()" and aliases==[local]:
        return callback, handle, local


def _emit(path, parent, args):
    key = binding_key(path, "Control")
    owner = binding_key(parent, "Dialog")
    scan = galaxy("SharedUIParent").replace("@count","1").replace("@handle[slot]",parent)
    make = "UMSX_libNtve_gf_CreateDialogItemButton(owner,"+",".join(args)+")"
    body = (galaxy("SharedUIFactory").replace("@key",key).replace("@parent",scan.rstrip())
            .replace("@verify",galaxy("SharedUIVerify").rstrip()).replace("@setters","")
            .replace("@create",make))
    body += galaxy("SharedUIOwner").replace("@key",key).replace("@count","1").replace("@handle",parent)
    # A parent created on another path would make a nonempty mask ambiguous.
    return body, f' || ((mask>0)!=UMS_LoadBool("{owner}Live"))', 0


def bind(tree, shared, recipes, graph, builders, startup, excluded, report, lines, rows):
    groups = tree.get("attachedButtons", ())
    if not groups or not tree.get("sharedStartup"):
        return
    facts = tree["widgets"]
    if facts.get("unknownRetirement",facts["all"]) or facts.get("opaqueRetirement"):
        return
    registry = ObjectRegistry(facts)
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
            route = _click(tree, name, uses.get(name, ()))
            if not route:
                break
            entries.append((path,args,route))
        else:
            for path,args,(fn,trigger,local) in entries:
                body, check, before = _emit(path,parent,args)
                first = entries[0][0]
                if path!=first:
                    # All arrays are filled by PlayerGroupAll in the same turn.
                    # Reject a damaged seat bit even when the mask is nonempty.
                    first_key = binding_key(first, "Control")
                    check += f' || mask+1!=UMS_LoadInt("{first_key}Slots47")'
                recipes[path] = body, check, before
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
