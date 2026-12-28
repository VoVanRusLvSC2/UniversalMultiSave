"""Verify animation ownership in the packaged Galaxy token stream."""
import re
from collections import Counter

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


def _grid_routes(stream, ends):
    """Match both compiled uses of a grid cell, including all indices."""
    routes = {"true": Counter(), "false": Counter()}
    local = re.compile(r"^umsLocal_(i[0-9]+)_*$")
    # The complete history function is matched separately, including
    # its two transfers of earlier generations under their own keys.
    history_end = -1
    for i, token in enumerate(stream):
        if token.text=="UMSF50_GridHistory" and i+1 in ends:
            start = ends[i+1]+1
            if stream[start].text=="{":
                history_end = ends[start]
        if i<history_end:
            continue
        if token.text != "UMSL_Grid" or i+1 not in ends or stream[i+1].text != "(":
            continue
        end = ends[i+1]
        if stream[i+2].text == "string":
            continue  # Declaration.
        phase = stream[end-1].text
        if phase not in routes or stream[end-2].text != "," or stream[i+3].text != ",":
            raise ValueError("Invalid grid fade call")
        path = "".join(local.sub(r"\1", t.text) for t in stream[i+4:end-2])
        routes[phase][path] += 1
    if routes["true"] != routes["false"] or any(n != 1 for n in routes["true"].values()):
        raise ValueError("Unpaired or repeated grid fade route")
    return set(routes["true"])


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
    # Standalone click-index snippets have no binding report or
    # library runtime. Check the full paired routes on packaged maps.
    grids = _grid_routes(stream, ends) if rows else set()
    if rows:
        from .startup_grids import verify as verify_startup_grids
        verify_startup_grids(stream, ends, rows, grids)
    if not owned and not grids:
        return 0
    missing = (owned | grids) - fades
    if missing:
        raise ValueError(f"Missing fade route for {min(missing)}")
    bodies = _bodies(stream, ends)
    for phase, flag in (("Pause", "true"), ("Resume", "false")):
        if bodies[f"UMSF48_{phase}Fades"] != "if(runActions){UMSF48_WidgetFades(" + flag + ");}returntrue;":
            raise ValueError(f"Invalid {phase} fade callback")
    body = bodies["UMSF48_WidgetFades"]
    if body.count("UMSX_HoldControl(") != len(fades):
        raise ValueError("Missing or repeated animation dispatch")
    for path in sorted(grids):
        prefix = f'id={path};if(id>0&&DataTableValueExists(true,"UMS.fadeEnd."+IntToString(id))'
        if body.count(prefix + "){UMSX_HoldControl(id,pause);}") + body.count(
            prefix + '&&!DataTableValueExists(true,"UMS47.ExternalUIRetired")){UMSX_HoldControl(id,pause);}'
        ) != 1:
            raise ValueError(f"Wrong animation grid slot for {path}")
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
    return len(owned | grids)
