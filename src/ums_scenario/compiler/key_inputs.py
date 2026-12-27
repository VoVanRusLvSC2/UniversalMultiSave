"""Observe a dynamic key only on a proven permanent startup subscription."""
from ..frontend.recovery_ast import call_sites, startup_key_inputs
from ..parser.lexer import tokens, pairs
from ..templates import galaxy

EVENT = "TriggerAddEventKeyPressed"


def template(name, number, field):
    return galaxy(name).replace("@id", str(number)).replace("@field", field)


def observe(original, code, runtime, libraries, scripts):
    from ..frontend.recovery_ast import startup_unit_inputs
    if EVENT in code and "EventKeyPressed" in code.replace(EVENT,""):
        code,runtime=_observe(original,code,runtime,libraries,scripts.key_inputs,
            startup_key_inputs(original),EVENT,"KeyInput50","UMSK50",("EventKeyPressed",))
    event="TriggerAddEventUnitRegion"
    if event in code and "UnitRefFromUnit" in code:
        code,runtime=_observe(original,code,runtime,libraries,scripts.unit_inputs,
            startup_unit_inputs(original,scripts.region_ids),event,"UnitInput50","UMSE50",
            ("EventUnit","UnitRefFromUnit","RegionFromId"))
    return code,runtime


def _observe(original,code,runtime,libraries,registry,plans,event,recipe,prefix,symbols):
    if any(symbol in unit for unit in (original, code, runtime, *libraries.values())
           for symbol in (prefix+"_",prefix.lower())):
        return code, runtime
    if not plans:
        return code, runtime
    # Match the full call in both programs. A transformed or moved listener
    # must never borrow a certificate from a different event.
    def sites(source):
        calls = call_sites(source, {event})
        if not calls:
            return {}
        stream = list(tokens(source))
        offsets = {t.start:i for i,t in enumerate(stream)}
        ends = pairs(stream)
        found = {}
        for start, _, name in calls:
            i = offsets[start]
            field = stream[i+2].text
            if field in plans:
                args = "".join(t.text for t in stream[i+1:ends[i+1]+1])
                getter=None
                if recipe=="UnitInput50":
                    calls=[t.start for t in stream[i+2:ends[i+1]] if t.text=="EventUnit"]
                    if len(calls)!=1:
                        found[field]=None
                        continue
                    getter=calls[0]
                found[field] = None if field in found else (start,args,getter)
        return found

    before, after = sites(original), sites(code)
    patches, definitions = [], []
    for field,callback in sorted(plans.items()):
        if not before.get(field) or not after.get(field):
            continue
        if any(symbol in unit for unit in libraries.values()
               for symbol in (field, callback, event, *symbols)):
            continue
        start,args,_ = after[field]
        if before[field][1]!=args or not code.startswith(event,start):
            continue
        number = len(definitions)+1
        definitions.append(template(recipe,number,field))
        registry[field] = (number,callback,args)
        patches.append((start,event,prefix+"_Listen"+str(number)))
        if recipe=="UnitInput50":
            getter=after[field][2]
            patches.append((getter,"EventUnit",prefix+"_Unit"+str(number)))
    for start,old,name in sorted(patches,reverse=True):
        code = code[:start]+name+code[start+len(old):]
    return code, "".join(definitions)+runtime
