"""Couple a mutable union and its exclusive region listener across rollback."""
import json
from ..frontend.recovery_ast import _query, _parser_input, SourcePositions, index
from ..presentation import binding_key
from ..templates import galaxy
from .region_observers import EVENT, exclusive_owner, phase_calls, receipt


def discover(state, sources, readers):
    required = {"RegionAddRegion/2/0", EVENT+"/4/2"}
    kinds = {path: kind for path,kind,dims in state.rows if not dims}
    startup = dict(state.startup_regions)
    for i, src in enumerate(sources):
        if EVENT not in src or "RegionAddRegion" not in src:
            continue
        tree = index(src)
        if tree["errors"]:
            continue
        candidates = [path for path,form,deps in tree.get("privateShapes", ())
                      if path in startup and kinds.get(path)=="region" and "[" not in path
                      and form in ("RegionRect","RegionCircle")
                      and required.issubset(deps) and readers(set(deps)-required)]
        if not candidates:
            continue
        text = _parser_input(src)
        positions = SourcePositions(text)
        others = [s for j,s in enumerate(sources) if i!=j]
        for area, part, handler, direction, start, end in json.loads(
                _query("umsUnionListeners",text,json.dumps(candidates))):
            if kinds.get(handler)!="trigger" or any(
                    term in other for other in others for term in (area.split(".")[0],handler,EVENT,"RegionAddRegion","EventUnitRegion")):
                continue
            callback=exclusive_owner(text,positions,start,end,handler,others)
            if callback:
                state.union_candidates[area]=(handler,callback,direction,startup[area],part)


def render(area, plan):
    handler,callback,direction,base,part = plan
    return (galaxy("UnionListener50").replace("@receipt",receipt(handler,callback,area,direction,"(actual>1)"))
            .replace("@area",area).replace("@handler",handler)
            .replace("@callback",callback).replace("@key",binding_key(area,"region"))
            .replace("@enter",direction).replace("@base",base).replace("@part",part))


def emit(plans, action):
    return phase_calls(plans,action,"UMSU50_IO","region")
