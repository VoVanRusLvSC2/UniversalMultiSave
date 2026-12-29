"""Adapt immutable Recovery trees to startup window and geometry plans."""
from ..frontend.recovery_ast import index
from ..native import core


def _apply(report, updates, notes):
    for i, line in updates:
        report[i] = line
    report.extend(notes)


def bind(source, owners, kinds, eligible, blocked, includes, builders, report):
    if not kinds:
        return {}
    tree = index(source)
    if tree["errors"] or not tree["widgets"].get("startupWindows"):
        return {}
    plans, updates, notes = core.private_panels(
        tree["widgets"], owners, set(kinds), set(eligible), set(blocked) | set(builders), set(includes), report)
    _apply(report, updates, notes)
    builders.update((owner, recipe) for owner, recipe, _ in plans)
    return {owner: (recipe, image) for owner, recipe, image in plans}


def _geometry(source, routes, triggers, excluded, positioned=(), report=()):
    tree = index(source)
    if tree["errors"] or not tree.get("widgets", {}).get("startupPositions"):
        return set(), [], [], []
    return core.startup_geometry(tree["widgets"], dict(routes), triggers, excluded, set(positioned), list(report))


def static_bindings(source, routes, triggers, excluded):
    return _geometry(source, routes, triggers, excluded)[0]


def positions(source, routes, positioned, triggers, excluded, report):
    if not routes or not positioned or not source:
        return {}
    _, hooks, updates, notes = _geometry(source, routes, triggers, excluded, positioned, report)
    _apply(report, updates, notes)
    return {field: (layout, sized, "Button") if button else (layout, sized)
            for field, layout, sized, button in hooks}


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
