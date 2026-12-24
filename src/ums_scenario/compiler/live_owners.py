"""Connect surviving controls to their named dialog across Recovery bindings."""
from collections import defaultdict

from ..frontend.recovery_ast import index
from ..source import shape
from ..templates import galaxy


def project_parent(parent, child, projections, dimensions):
    """Project the child loop indices onto the named parent, after bounds checks."""
    axes = projections.get((shape(child), shape(parent)), set())
    if len(axes) != 1 or None in axes:
        return None
    axes = next(iter(axes))
    outer = dimensions.get(parent, ())
    inner = dimensions.get(child, ())
    if len(axes) != len(outer) or not axes:
        return None
    for axis, (_, size) in zip(axes, outer):
        if not 0 <= axis < len(inner) or int(inner[axis][1]) > int(size):
            return None
    # Substitute simultaneously, including permutations such as [j][i].
    parts = parent.split("[")
    return parts[0] + "".join("[" + inner[axis][0] + "]" + part.split("]", 1)[1]
                              for axis, part in zip(axes, parts[1:]))


def resolve(tree, fields, dimensions=None):
    """Match typed scalar windows to controls, preserving all child indices.

    wholeRecords includes ordinary uses of integer handles. Only a record
    root can hide writes to its members via a whole-structure operation.
    """
    facts = tree.get("widgets")
    if tree["errors"] or not facts or facts.get("unknownRetirement", facts["all"]):
        return {}
    windows_only = facts.get("liveWindows", ())
    valid = {name for name, _, _ in windows_only if "[]" in name} - set(facts.get("badLiveWindows", ()))
    excluded = (set(facts["invalidWrites"]) - valid) | set(facts["destroyed"])
    projections = defaultdict(set)
    for child, parent, axes in facts.get("ownerIndices", ()):
        projections[child, parent].add(tuple(axes) if axes else None)
    whole = set(tree.get("wholeRecords", ()))
    globals_ = {name: kind for name, kind, *_ in tree["state"]["globals"]}
    candidates = {}
    for path, kind in fields.items():
        name = shape(path)
        root = name.split(".", 1)[0].split("[", 1)[0]
        if root in excluded or name in excluded or root not in globals_ or root in {"k","p","mask"}:
            continue
        if "." in name:
            if root in whole:
                continue
        elif globals_[root] != "int":
            continue
        if kind == "Control" or kind == "Dialog":
            candidates[name] = (kind, path)

    origins = defaultdict(set)
    windows = defaultdict(set)
    for name, kind, owner in [*facts["widgetOwners"], *windows_only]:
        if name in candidates and candidates[name][0] == kind:
            origins[name].add(owner)
    for name, owners in origins.items():
        if candidates[name][0] == "Dialog" and len(owners) == 1:
            site = next(iter(owners))
            if site.startswith("#"):
                windows[site].add(name)
                windows[name].add(name)
    result = {}
    for name, owners in origins.items():
        kind, path = candidates[name]
        if kind != "Control" or any(len(windows[owner]) != 1 for owner in owners):
            continue
        parents = set().union(*(windows[owner] for owner in owners))
        if len(parents) == 1:
            parent = parents.pop()
            if "[]" in parent:
                # A constructor position alone cannot identify its indexed slot.
                if owners != {parent}:
                    continue
                parent = project_parent(candidates[parent][1], path, projections, dimensions or {})
            if parent:
                result[path] = parent
    return result


def emit(source, fields, exclude, report, lines, rows):
    """Never claim a field already handled by a specialized restore route."""
    if not fields or "DialogControl" not in source:
        return {}
    dimensions = {p: loops for p, _, loops in rows}
    owners = resolve(index(source), {p:t for p,t in fields.items() if p not in exclude}, dimensions)
    if owners:
        lines.append(galaxy("LiveOwner"))
        for path, parent in sorted(owners.items()):
            report.append(f"LiveOwnerCheck\tControl\t{path}\t{parent}")
    return owners


def guard(stmt, field, parent, save):
    flag = "true" if save else "false"
    return f"if (!UMSF48_LiveOwner(k,{field},{parent},{flag})) {{ return; }} " + stmt


def preflight(checks, key_line, path, parent, loops):
    """Check current indexed slots before rollback, then recheck on use.

    Global symbols here start with gv_ or a library prefix, so the generated
    preflight locals k and i0..iN cannot shadow an owner.
    """
    for index, size in loops:
        checks.append(f"        {index}=0; while ({index}<{size}) {{")
    # Large grids often have many vacant cells. Keep even the diagnostic
    # key construction off the empty path, as well as native owner reads.
    checks.extend((f"        if ({path}>0) {{", key_line,
                   f"            if (!UMSF48_LiveOwner(k,{path},{parent},true)) {{ return false; }}",
                   "        }"))
    for index, _ in reversed(loops):
        checks.append(f"        {index}+=1; }}")
