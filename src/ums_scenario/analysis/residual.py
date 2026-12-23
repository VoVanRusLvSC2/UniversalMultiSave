"""Find surviving native helper stacks after successful continuation lowering."""

from bisect import bisect_right
from collections import Counter, defaultdict

from ..frontend.recovery_ast import index


def helper_waits(source, patches, converted, includes=()):
    """Subtract only complete call expressions inside committed replacement spans."""
    tree = index(source)
    bodies = tree["functions"]
    names = {name for _, _, name in bodies if name.startswith("gf_")}
    if not names:
        return
    roots = set(tree["helperRefs"]) & names
    # Incomplete syntax prevents a proof that all incoming calls were lowered.
    if tree["errors"]:
        roots.update(names)
    starts = [a for a, _, _ in patches]
    edges = defaultdict(set)
    waits = Counter()
    for a, b, owner, target, _ in tree["calls"]:
        caller = bodies[owner][2] if owner >= 0 else None
        if target == "Wait" and caller in names:
            waits[caller] += 1
        if target not in names:
            continue
        i = bisect_right(starts, a) - 1
        if i >= 0 and b <= patches[i][1]:
            continue
        if caller in names:
            edges[caller].add(target)
        else:
            roots.add(target)
    for code in includes:
        external = index(code)
        if external["errors"]:
            roots.update(names)
        roots.update(names.intersection(external["helperRefs"]))
        roots.update(target for _, _, _, target, _ in external["calls"] if target in names)
    pending = list(roots)
    while pending:
        for target in edges[pending.pop()]:
            if target not in roots:
                roots.add(target)
                pending.append(target)
    for name, count in waits.items():
        if name in roots:
            yield "NativeWait", count, name, "function call stack"
        elif name not in converted:
            yield "UnusedHelper", count, name, "no surviving entry"
