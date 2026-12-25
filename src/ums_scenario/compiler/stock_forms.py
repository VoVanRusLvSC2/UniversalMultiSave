"""Rebuild literal stock forms without replaying profile or gameplay actions."""
from collections import Counter
from ..frontend.recovery_ast import index
from ..presentation import binding_key


def bind(source, report, eligible, blocked, owners, kinds, builders, fixed, includes):
    if "c_triggerControlTypeCheckBox" not in kinds.values():
        return {}, {}
    facts = index(source)["widgets"]
    forms, checks = {}, {}
    sites = Counter(name for name, kind, _ in facts["registrations"] if kind == "Dialog")
    for spec in facts.get("stockForms", ()):
        owner = spec["owner"]
        children = [name for _, _, name in spec["children"] if name]
        members = {child for child, parent in owners.items() if parent == owner}
        if (owner not in eligible or owner in blocked or owner in builders or sites[owner] != 1
                or len(children) != len(members) or set(children) != members
                or includes.intersection([owner, *children, "DialogControlLastCreated", "DialogLastCreated",
                                          "EventDialogControl", "DialogControlGetDialog", "DialogDestroy",
                                          "DialogDestroyAll", "DialogControlDestroy", "DialogControlDestroyAll"])):
            continue
        if any(name and kinds.get(name) != "c_triggerControlType"+fn.removeprefix("libNtve_gf_CreateDialogItem")
               for fn, _, name in spec["children"]):
            continue
        listeners = {fixed[t]: t for t, n in Counter(spec["listeners"]).items() if n == 1 and t in fixed}
        routes = []
        for field, proof in spec["checks"]:
            events = Counter(proof["events"])
            if not events or not events.keys() <= listeners.keys() or includes.intersection(proof["helpers"]):
                continue
            for fn, count in events.items():
                routes.append(f"CheckedRoute49\tControl\t{field}\t{listeners[fn]}\t{fn}\t{field}\t{count}")
            checks[field] = "CheckBox"
        if not routes:
            continue
        recipe = ["DialogCreate("+",".join(spec["args"])+");", owner+"=DialogLastCreated();"]
        for fn, args, name in spec["children"]:
            dst = name+"=" if name else ""
            recipe.append(dst+"UMSX_"+fn+"("+",".join([owner, *args])+");")
        builders[owner] = "\n".join(recipe)
        forms[owner] = children
        report.extend(routes)
        report.append(f"StockForm49\tDialog\t{owner}\t{len(spec['children'])}\t{','.join(children)}")
        for field in children:
            report.append(f"SplitChild48\tControl\t{field}\t{owner}")
        for i, line in enumerate(report):
            if line.startswith(f"Partial\tDialog\t{owner}\t"):
                report[i] = f"Partial\tDialog\t{owner}\tStock form with ordered children. External profile data remains live."
    return forms, checks
