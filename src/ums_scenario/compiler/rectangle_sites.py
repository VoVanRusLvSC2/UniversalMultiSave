"""Require positive origin evidence when a placed lookup is not in Regions."""
from ..frontend.recovery_ast import _analysis
from ..native import core
from ..presentation import binding_key


def bind(path, source, handoffs, scripts, report):
    if not handoffs or path not in scripts.rectangle_candidates or "." in path:
        return
    key = binding_key(path, "region")
    helper = "UMSF50_RecordRect"+key
    reserved = (helper, "umsf50Rectangle"+key)
    if any(n in body for n in reserved for body in (handoffs.source,*handoffs.includes.values())):
        return
    # A packed map may delegate every assignment to one component.
    # Require all creation sites in one file. Workers may read the field.
    owners = [p for p,body in handoffs.includes.items() if path in body]
    if owners:
        if len(owners)!=1:
            return
        from .displaced import Handoffs
        owner = owners[0]
        handoffs = handoffs.include_edits.setdefault(owner,Handoffs(handoffs.includes[owner]))
    edits = core.rectangle_edits(source, handoffs.map_script, path, set(handoffs.edits), _analysis())
    if not edits:
        return
    handoffs.edits.update(edits)
    handoffs.rectangle_helpers.append(helper)
    ids, effects, missing = scripts.rectangle_candidates[path]
    report.append(f"RectangleWitness50\t{path}\t{len(edits)}\t"+",".join(map(str,missing)))
    return ids, (*effects,"UnlistedOrigin")
