"""Bind private startup windows only after every named child has a repair path."""

from collections import Counter

from ..frontend.recovery_ast import index
from ..source import shape


def bind(source, owners, kinds, eligible, blocked, includes, builders, report):
    """Keep window allocation separate from the per-cell property pass.

    An image inside the helper is decoration, never a named child. It must
    be released together with the unpublished window on allocation failure.
    """
    if not kinds:
        return {}
    facts = index(source)["widgets"]
    # Compare Recovery offsets in the same AST coordinate space. A mere
    # count cannot distinguish an anonymous child and two alias handoffs.
    origins = {}
    for site, _, _, offset in facts.get("rawControls", ()):
        origins.setdefault(facts["widgetOwners"][site][0], []).append(offset)
    for site, offset in facts.get("linkedOrigins", ()):
        origins.setdefault(facts["widgetOwners"][site][0], []).append(offset)
    plans = {}
    for spec in facts.get("startupWindows", ()):
        owner = spec["owner"]
        if (owner not in eligible or owner in builders or owner in blocked
                or includes.intersection([owner, spec["helper"], *spec["chain"]])):
            continue
        children = sorted(child for child, parent in owners.items() if parent == owner)
        offsets = Counter(pos for child in children for pos in origins.get(shape(child), ()))
        if (len(children) != len(spec["origins"]) or offsets != Counter(spec["origins"])
                or not set(children).issubset(kinds)
                or any(shape(child).split(".")[0].split("[")[0] in includes for child in children)):
            continue
        plans[owner] = (spec["recipe"], spec["image"])
        builders[owner] = spec["recipe"]
        for child in children:
            report.append(f"SplitChild48\tControl\t{child}\t{owner}")
        report.append(f"StartupWindow48\tDialog\t{owner}\t{spec['helper']}\t{len(children)}")
        for i, row in enumerate(report):
            if row.startswith(f"Partial\tDialog\t{owner}\t"):
                report[i] = (f"Partial\tDialog\t{owner}\tRecreate private startup window and {len(children)} "
                             "typed child fields. Template appearance and input require verification.")
    return plans


def static_bindings(source, routes, triggers, excluded):
    """Only capture identity for unique startup hooks without script-owned writes."""
    facts = index(source)
    if facts["errors"]:
        return set()
    bindings = dict(routes)
    result = set()
    for field, layout, writes, callback, trigger, sized in facts.get("widgets", {}).get("startupPositions", ()):
        if writes or sized or triggers.get(trigger) != callback or field.split(".")[0] in excluded:
            continue
        if bindings.get(field) == [[[], "c_triggerControlTypePanel", layout]]:
            result.add(field)
    return result


def positions(source, routes, positioned, triggers, excluded, report):
    """Cover only authored geometry on one immutable, startup-bound stock path."""
    if not routes or not positioned or not source:
        return {}
    facts = index(source)
    if facts["errors"]:
        return {}
    bindings = dict(routes)
    result = {}
    for field, layout, writes, callback, trigger, sized in facts.get("widgets", {}).get("startupPositions", ()):
        if not writes or field.split(".")[0] in excluded or field not in positioned or triggers.get(trigger) != callback:
            continue
        button=not sized and bindings.get(field)==[[[], "c_triggerControlTypeButton", layout]]
        if not button and bindings.get(field) != [[[], "c_triggerControlTypePanel", layout]]:
            continue
        prefix = f"Partial\tControl\t{field}\tStock layout with 1 binding rules."
        for i, row in enumerate(report):
            if row.startswith(prefix):
                geometry = "position and size" if sized else "position only"
                report[i] = (f"Supported\tControl\t{field}\tStartup {'button' if button else 'panel'}, {geometry} ({writes} writes). "
                             "Path, type and per-player geometry checked. Engine template internals excluded.")
                report.append(f"StartupPosition48\tControl\t{field}\t{layout}")
                if sized:
                    report.append(f"StartupSize49\tControl\t{field}\t{layout}")
                result[field] = (layout, sized, "Button") if button else (layout, sized)
                break
    return result


def layout_recipes(source, positioned=None):
    """Only direct AST-proven stock bindings with immutable layout paths."""
    tree = index(source)
    if tree["errors"]:
        return {}
    if positioned is not None:
        startup=tree.get("widgets",{}).get("startupPositions",())
        fixed={name for name,_,_,_,_,sized in startup if not sized}
        moved=set(tree["positionedLayouts"]) | {name for name,_,writes,*_ in startup if writes}
        for name,rows in tree["stockRecipes"]:
            if (name in fixed and name in tree["positionedLayouts"] and len(rows)==1
                    and not rows[0][0] and rows[0][1]=="c_triggerControlTypeButton"):
                positioned.add(name)
            if name in moved and all(r[1]=="c_triggerControlTypePanel" for r in rows):
                positioned.add(name + "".join(f"[i{j}]" for j in range(len(rows[0][0]))))
    return {
        name + "".join(f"[i{j}]" for j in range(len(rows[0][0]))): rows
        for name, rows in tree["stockRecipes"]
    }
