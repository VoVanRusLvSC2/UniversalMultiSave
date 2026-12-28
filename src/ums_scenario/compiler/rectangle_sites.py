"""Require positive origin evidence when a placed lookup is not in Regions."""
from bisect import bisect_left
import json
import re

from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import SDK, _parser_input, _sdk_chunks
from ..presentation import binding_key
from ..templates import galaxy


def bind(path, source, handoffs, scripts, report):
    if not handoffs or path not in scripts.rectangle_candidates or "." in path:
        return
    key = binding_key(path, "region")
    helper = "UMSF50_RecordRect"+key
    reserved = (helper, "umsf50Rectangle"+key)
    if any(n in body for n in reserved for body in (handoffs.source,*handoffs.includes.values())):
        return
    bundle = "\n".join((*_sdk_chunks(), (SDK/"rectangle_sites.js").read_text(encoding="utf-8")))
    query = RecoveryQueries(bundle, False).get("umsRectangleSites")
    # A packed map may delegate every assignment to one component.
    # Require all creation sites in one file. Workers may read the field.
    owners = [p for p,body in handoffs.includes.items() if path in body]
    if owners:
        if len(owners)!=1:
            return
        from .displaced import Handoffs
        owner = owners[0]
        handoffs = handoffs.include_edits.setdefault(owner,Handoffs(handoffs.includes[owner]))
    script = _parser_input(handoffs.map_script)
    found = json.loads(query(script,path))
    if not found or len(found)!=len(json.loads(query(_parser_input(source),path))):
        return
    wide = [m.start()+i+1 for i,m in enumerate(re.finditer(r"[\U00010000-\U0010ffff]",script))]
    edits = {}
    for pair in found:
        lo,hi = (n-bisect_left(wide,n) for n in pair)
        if lo in handoffs.edits or handoffs.map_script[lo:hi]!=script[lo:hi]:
            return
        edits[lo] = hi, helper+"("
    handoffs.edits.update(edits)
    handoffs.rectangle_helpers.append(helper)
    ids, effects, missing = scripts.rectangle_candidates[path]
    report.append(f"RectangleWitness50\t{path}\t{len(edits)}\t"+",".join(map(str,missing)))
    return ids, (*effects,"UnlistedOrigin")


def render(key, ids, witnessed):
    body = galaxy("MixedRect49").replace("@ids"," || ".join(f"code=={i+2}" for i in ids))
    if witnessed:
        body = galaxy("RectangleWitness50")+body.replace(
            "if (code==0)", "if (code==0 && area!=null && area==umsf50Rectangle@key)"
        ).replace("return UMSF47_RebuildShape(k,false,current);",
                  "return UMSF50_RecordRect@key(UMSF47_RebuildShape(k,false,null));")
    return body.replace("@key",key)
