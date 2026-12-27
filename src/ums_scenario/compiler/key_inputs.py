"""Observe a dynamic key only on a proven permanent startup subscription."""
from ..frontend.recovery_ast import call_sites, startup_key_inputs
from ..parser.lexer import tokens, pairs
from ..templates import galaxy

EVENT = "TriggerAddEventKeyPressed"


def template(name, number, field):
    return galaxy(name).replace("@id", str(number)).replace("@field", field)


def observe(original, code, runtime, libraries, scripts):
    # The getter name is also a suffix of the registration native. Skip
    # maps with only constant bindings before constructing another AST.
    if EVENT not in code or "EventKeyPressed" not in code.replace(EVENT,""):
        return code, runtime
    if any(symbol in unit for unit in (original, code, runtime, *libraries.values())
           for symbol in ("UMSK50_", "umsk50")):
        return code, runtime
    plans = startup_key_inputs(original)
    if not plans:
        return code, runtime
    # Match the full call in both programs. A transformed or moved listener
    # must never borrow a certificate from a different event.
    def sites(source):
        calls = call_sites(source, {EVENT})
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
                found[field] = None if field in found else (start,args)
        return found

    before, after = sites(original), sites(code)
    patches, definitions = [], []
    for field,callback in sorted(plans.items()):
        if not before.get(field) or not after.get(field):
            continue
        if any(symbol in unit for unit in libraries.values()
               for symbol in (field, callback, EVENT, "EventKeyPressed")):
            continue
        start,args = after[field]
        if before[field][1]!=args or not code.startswith(EVENT,start):
            continue
        number = len(definitions)+1
        definitions.append(template("KeyInput50",number,field))
        scripts.key_inputs[field] = (number,callback,args)
        patches.append((start,"UMSK50_Listen"+str(number)))
    for start,name in sorted(patches,reverse=True):
        code = code[:start]+name+code[start+len(EVENT):]
    return code, "".join(definitions)+runtime
