"""Verify animation ownership in the packaged Galaxy token stream."""
import re

from ..presentation import binding_key


def _bodies(stream, ends):
    names = {"UMSF48_WidgetFades", "UMSF48_PauseFades", "UMSF48_ResumeFades"}
    bodies = {}
    local = re.compile(r"^umsLocal_(id|i[0-9]+|pause|runActions)_*$")
    for i, token in enumerate(stream):
        if token.text not in names or i+1 not in ends or stream[i+1].text != "(":
            continue
        start = ends[i+1] + 1
        if start >= len(stream) or stream[start].text != "{":
            continue
        if token.text in bodies:
            raise ValueError(f"Duplicate fade callback {token.text}")
        bodies[token.text] = "".join(local.sub(r"\1", t.text) for t in stream[start+1:ends[start]])
    if bodies.keys() != names:
        raise ValueError("Incomplete fade callbacks")
    return bodies


def verify_widget_fades(stream, ends, rows):
    """Match the destination, slot coordinates and guarded hold call."""
    parents = {}
    owned = set()
    fades = set()
    for row in rows:
        kind, _, payload = row.partition("\t")
        if kind not in {"WidgetFactory", "ScalarWidgetFactory", "WidgetFadeHold", "DirectClaim48", "GuardedClaim48", "BorrowedSlot48", "BranchClaim48"}:
            continue
        category, path, *_ = payload.split("\t")
        if category != "Control":
            continue
        if kind == "GuardedClaim48":
            parents[path] = payload.split("\t")[2]
        if kind == "WidgetFadeHold":
            if path in fades:
                raise ValueError(f"Duplicate fade route for {path}")
            fades.add(path)
        else:
            owned.add(path)
    if not owned:
        return 0
    missing = owned - fades
    if missing:
        raise ValueError(f"Missing fade route for {min(missing)}")
    bodies = _bodies(stream, ends)
    for phase, flag in (("Pause", "true"), ("Resume", "false")):
        if bodies[f"UMSF48_{phase}Fades"] != "if(runActions){UMSF48_WidgetFades(" + flag + ");}returntrue;":
            raise ValueError(f"Invalid {phase} fade callback")
    body = bodies["UMSF48_WidgetFades"]
    if body.count("UMSX_HoldControl(") != len(fades):
        raise ValueError("Missing or repeated animation dispatch")
    for path in sorted(owned):
        key = '"' + binding_key(path, "Control") + '"'
        for axis in re.findall(r"\[(i[0-9]+)\]", path):
            key += '+"_"+IntToString(' + axis + ')'
        route = (f'id={path};if(id>0&&DataTableValueExists(true,"UMS.fadeEnd."+IntToString(id))'
                 f'&&UMSL47_Owns({key},true,id)){{UMSX_HoldControl(id,pause);}}')
        if path in parents:
            route = route.replace(f"UMSL47_Owns({key},true,id)",
                                  f"UMSL48_OwnsChild({key},id,{parents[path]})")
        if body.count(route) != 1:
            raise ValueError(f"Wrong animation owner or slot for {path}")
    return len(owned)
