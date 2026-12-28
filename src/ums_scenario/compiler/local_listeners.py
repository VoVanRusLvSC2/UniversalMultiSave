"""Lifetime and observed bounds for an unaliased local region event."""
import json

from ..frontend.recovery_ast import _query, _parser_input, SourcePositions
from ..presentation import binding_key
from ..templates import galaxy
from .region_observers import EVENT, exclusive_owner, phase_calls


def discover(state, sources):
    kinds={field:t for field,t,dims in state.rows if not dims}
    for i,src in enumerate(sources):
        if EVENT not in src or "RegionRect" not in src or "DataTableClear" in src:
            continue
        text=_parser_input(src)
        positions=SourcePositions(text)
        others=[s for j,s in enumerate(sources) if i!=j]
        for guard,handler,area,enter,start,end in json.loads(_query("umsLocalListeners",text)):
            if (kinds.get(guard)!="bool" or kinds.get(handler)!="trigger" or
                    any(term in s for s in others for term in
                        (guard,handler,"EventUnitRegion","DataTableClear","UMS.eventRegion."))):
                continue
            callback=exclusive_owner(text,positions,start,end,handler,others)
            if callback:
                state.local_events[guard]=(handler,callback,area,enter)


def render(guard,plan):
    handler,callback,_,enter=plan
    return (galaxy("LocalListener50").replace("@key",binding_key(guard,"bool"))
            .replace("@handler",handler).replace("@callback",callback)
            .replace("@guard",guard).replace("@enter",enter))


def emit(plans,action):
    return phase_calls(plans,action,"UMSL50_IO","bool")
