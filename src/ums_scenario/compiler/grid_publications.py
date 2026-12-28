"""Join AST publications in the lowered map to the typed grid registry."""
from bisect import bisect_left
from collections import Counter, defaultdict
import json
import re

from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import _parser_input
from ..presentation import binding_key
from ..source import shape
from ..templates import galaxy
from .startup_grids import _bundle


def address(path, target, kind):
    axes = re.findall(r"\[(\w+)\]", target)
    if shape(target)!=shape(path) or len(axes)!=target.count("["):
        raise ValueError("Invalid grid receipt "+target)
    return '"'+binding_key(path,kind)+'"'+''.join('+"_"+IntToString('+x+')' for x in axes)


def prefix(path, target, owner, panel):
    key = address(path,target,"Control")
    if panel:
        host = address(panel,owner,"Control")
    else:
        host = '"D'+binding_key(shape(owner),"Dialog")+'"'
    return f'UMSF50_GridClaim({key},{host},{owner},{str(bool(panel)).lower()},'


def bind(source, handoffs, plans, lines, report):
    if not handoffs or not plans or "UMSF50_GridClaim" in handoffs.source:
        return {}
    fields = {shape(p):p for p in plans}
    query = RecoveryQueries(_bundle(), False).get("umsGridSites")
    script = _parser_input(handoffs.map_script)
    requested = json.dumps(sorted(fields))
    found = json.loads(query(script, requested))
    original = _parser_input(source)
    sites = found if original == script else json.loads(query(original, requested))
    authored = defaultdict(Counter)
    for fn,target,owner,maker,_,_ in sites:
        authored[fields[shape(target)]][fn,target,owner,maker] += 1
    wide = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]",script))]
    groups = defaultdict(list)
    for fn,target,owner,maker,start,end in found:
        lo,hi = (n-bisect_left(wide,n) for n in (start,end))
        groups[fields[shape(target)]].append((fn,target,owner,maker.removeprefix("UMSX_"),lo,hi))
    bound = {}
    # Panels must already have an independent stamp before any member
    # captures a reference to them. Never accept a partially joined family.
    for path in sorted(plans,key=lambda p:(plans[p][0]!="c_triggerControlTypePanel",p)):
        _, declarations, _ = plans[path]
        entries = groups[path]
        if not entries or Counter(r[:4] for r in entries) != authored[path]:
            continue
        if Counter((fn,op) for fn,_,op in declarations)!=Counter((r[0],r[3]) for r in entries):
            continue
        pending, receipts = {}, []
        for fn,target,owner,maker,start,end in entries:
            if start in handoffs.edits or start in pending or script[start:end]!="DialogControlLastCreated()":
                break
            panel = ""
            if maker=="DialogControlCreateInPanel":
                panel = fields.get(shape(owner))
                if panel not in bound or plans[panel][0]!="c_triggerControlTypePanel":
                    break
                if not any(row[0]==fn and row[4]<start for row in groups[panel]):
                    break
            elif "[" in owner:
                break
            pending[start] = end, prefix(path,target,owner,panel)
            receipts.append((fn,target,owner,panel or "-"))
        else:
            handoffs.edits.update(pending)
            bound[path] = sorted(receipts)
            for record in bound[path]:
                report.append("\t".join(("GridPublication50",path,*record)))
    if bound:
        handoffs.grid_publications = True
        lines.append(galaxy("GridHistory50"))
    return bound
