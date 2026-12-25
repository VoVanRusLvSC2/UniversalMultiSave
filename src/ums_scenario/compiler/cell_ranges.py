"""Compile a total index-to-kind function for mixed native arrays."""
from collections import defaultdict

from ..presentation import binding_key
from ..source import shape


def selector(path):
    return "UMSF48_Cell" + binding_key(path, "Control")


def definition(path, intervals):
    name = selector(path)
    body = [f"int {name}(int slot) {{"]
    for low, high, kind in intervals:
        body.append(f"    if (slot>={low} && slot<={high}) {{ return {kind}; }}")
    return "\n".join([*body, "    return -1;", "}"])


def candidates(tree, owners, dimensions, raw):
    facts = tree.get("widgets") or {}
    ranges = {i: (a, b) for i, a, b in facts.get("cellRanges", ())}
    if not ranges:
        return
    kinds = {i: kind for i, kind, *_ in facts.get("rawControls", ())}
    relative = {i for i, _ in facts.get("relativeControls", ())}
    sites = defaultdict(list)
    for i, (name, role, _) in enumerate(facts["widgetOwners"]):
        if role == "Control":
            sites[name].append(i)
    for path, parent in sorted(owners.items()):
        if path in raw or not path.endswith("[i0]"):
            continue
        axes = dimensions[path]
        writers = sites[shape(path)]
        if len(axes) != 1 or not writers or any(i not in ranges or i not in kinds or i in relative for i in writers):
            continue
        parts = sorted((*ranges[i], kinds[i]) for i in writers)
        limit = int(axes[0][1])
        if parts[0][0] != 0 or parts[-1][1] != limit-1:
            continue
        if any(a > b or (j and parts[j-1][1]+1 != a) for j, (a,b,_) in enumerate(parts)):
            continue
        yield path, parts


def bind_ranges(choices, raw, lines, report):
    for path, parts in choices.items():
        if path not in raw:
            continue
        lines.append(definition(path, parts))
        for low, high, kind in parts:
            report.append(f"CellRange48\tControl\t{path}\t{low}\t{high}\t{kind}")
