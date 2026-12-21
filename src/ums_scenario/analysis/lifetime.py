"""Map diagnostics are advisory. A call may legitimately be protected by a guard."""
from collections import deque
from ..parser.lexer import tokens


def call_chains(bodies):
    edges = {f.name: [c for c,_ in f.calls] for _,f in bodies}
    incoming = {c for targets in edges.values() for c in targets}
    queue = deque(n for n in edges if n not in incoming or n.endswith("_Func"))
    paths = {n:[n] for n in queue}
    while queue:
        caller = queue.popleft()
        for child in edges[caller]:
            if child in edges and child not in paths:
                paths[child] = paths[caller]+[child]
                queue.append(child)
    return paths


def observations(function, sites):
    """Report direct nulls and straight-line uses after removal or null assignment."""
    checks = {"UnitGetPosition":(0,), "RegionGetCenter":(0,),
              "RegionContainsPoint":(0,1), "UnitGetOwner":(0,),
              "PointGetX":(0,), "PointGetY":(0,), "PointGetHeight":(0,)}
    ts = list(tokens(function.body))
    stale = {}
    pending = {}
    by_index = {c.index:c for c in sites}
    for i,t in enumerate(ts):
        if t.text in ("{","}","else","case","default"):
            stale.clear()
            pending.clear()
        if t.text==";":
            stale.update(pending)
            pending.clear()
        if t.kind!="name":
            continue
        if i+2<len(ts) and ts[i+1].text=="=":
            stale.pop(t.text,None)
            if ts[i+2].text=="null":
                pending[t.text] = "assigned null"
        c = by_index.get(i)
        if c is None:
            continue
        if c.name in {"UnitRemove","RegionRemove","RegionDestroy"} and c.args:
            pending[c.args[0]] = "passed to "+c.name
        for arg in checks.get(c.name,()):
            if arg>=len(c.args):
                continue
            expr = c.args[arg]
            if expr=="null":
                yield c.index, f"Argument {arg+1} is null"
            elif expr in stale:
                yield c.index, f"Check argument {arg+1}. {expr} was {stale[expr]} earlier in this block"
