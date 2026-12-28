"""Validate interleaved repair in the delivered prepare pass."""
from collections import defaultdict

from types import SimpleNamespace

from ..native import core
from ..parser.lexer import tokens


def verify_runs(words, ends, rows, built):
    plans = defaultdict(list)
    families = {}
    seen = set()
    for row in rows:
        parts = row.split("\t")
        if parts[0] == "BranchOwner49":
            families[parts[2]] = (parts[4], int(parts[5]))
        if parts[0] != "BranchRun49":
            continue
        _, helper, callback, start, count, *members = parts
        if (not helper or not callback or not start.isdecimal() or not count.isdecimal()
                or not 0 < int(count) <= 2147483647-int(start) or len(members)<2
                or len(set(members))!=len(members) or seen.intersection(members)):
            raise ValueError("Invalid ordered branch manifest")
        plans[helper].append((callback,int(start),int(count),members))
        seen.update(members)
    claims = {r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t")
              and r.split("\t")[2] in families}
    if claims != seen:
        raise ValueError("Unverified branch order claim")
    if not plans:
        return set()
    covered=set()
    slots = {child:(kind, parent, codec) for _,_,child,parent,kind,codec,_ in built}
    starts = [i+3 for i,w in enumerate(words) if w=="UMS_AutoPrepareFields"
              and words[i+1:i+4]==["(",")","{"]]
    if len(starts)!=1:
        raise ValueError("Missing branch prepare pass")
    body = words[starts[0]+1:ends[starts[0]]]
    for helper, runs in plans.items():
        total = sum(n for _,_,n,_ in runs)
        members = {p for _,_,_,group in runs for p in group}
        if (members != {p for p,(fn,_) in families.items() if fn==helper}
                or any(families[p][1]!=total or p not in slots for p in members)
                or len({slots[p][1:] for p in members})!=1
                or any(slots[p][2]!="Raw48" for p in members)):
            raise ValueError("Incomplete ordered branch family")
        # Derive the expected block from the delivered manifest, independent
        # of the ordering used by the compiler to choose the insertion site.
        first_cell = runs[0][3][0]
        manifest = SimpleNamespace(branch_runs={helper: runs}, built=slots)
        block = core.branch_repairs([first_cell], manifest)[first_cell]
        expected = [t.text for t in tokens("\n".join(block))]
        matches = [i for i,w in enumerate(body) if w==expected[0] and body[i:i+len(expected)]==expected]
        if len(matches)!=1:
            raise ValueError("Missing or reordered branch replay")
        first=starts[0]+1+matches[0]
        covered.update(range(first,first+len(expected)))
    return covered
