"""Cross-check startup key observers and bank phases in the packed script."""
import re
from .packed_tokens import matching_names
from ..compiler.key_inputs import template
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import galaxy


def compact(script):
    return "".join(t.text for t in tokens(script))


def snapshot_phases(words,ends):
    phases = {}
    for i,word in enumerate(words[:-1]):
        if word in ("UMS_AutoSave","UMS_AutoCheckFields") and words[i+1]=="(":
            begin = ends[i+1]+1
            if words[begin]=="{":
                phases[word]="".join(words[begin+1:ends[begin]])
    return phases


def verify(stream, ends, rows):
    _verify(stream,ends,rows,"KeyInput","UMSK50","TriggerAddEventKeyPressed","Observed key checked before restore.")
    _verify(stream,ends,rows,"UnitInput","UMSE50","TriggerAddEventUnitRegion","Startup unit or effect filter checked before restore.")


# The group lookup is evaluated once, at registration. Re-evaluating the
# group on load could silently subscribe to a different unit.
_GROUP_EVENTS = {
    "TriggerAddEventUnitDied": ("", "TriggerAddEventUnitDied(handler,selector)", ""),
    "TriggerAddEventUnitRegion": (
        ",region area,bool enters", "UMSX_TriggerAddEventUnitRegion(handler,selector,area,enters)",
        r",RegionFromId\([0-9]+\),(?:true|false)"),
    "TriggerAddEventUnitRangePoint": (
        ",point center,fixed radius,bool enters",
        "UMSX_TriggerAddEventUnitRangePoint(handler,selector,center,radius,enters)",
        r",PointFromId\([0-9]+\),[0-9]+(?:\.[0-9]+)?,(?:true|false)"),
    "TriggerAddEventUnitCreated": (
        ",string abilityFilter,string unitFilter",
        "TriggerAddEventUnitCreated(handler,selector,abilityFilter,unitFilter)",
        r',"(?:[^"\\\r\n]|\\.)*",null'),
}


def _group_input(field, number, evidence):
    event, _, args = evidence.partition("(")
    if event not in _GROUP_EVENTS:
        raise ValueError(f"Unknown startup group event {field}")
    params, call, tail = _GROUP_EVENTS[event]
    lookup = (r"libNtve_gf_ConvertUnitToUnitGroup\(EventUnit\(\)\),[A-Za-z_]\w*\[(?:0|[1-9][0-9]*)\]"
              if event == "TriggerAddEventUnitCreated" else r"[A-Za-z_]\w*,[1-9][0-9]*")
    pattern = re.escape(field) + r",UnitRefFromUnit\(UnitGroupUnit\(" + lookup + r"\)\)" + tail + r"\)"
    if not re.fullmatch(pattern, args):
        raise ValueError(f"Unverified startup group selector {field}")
    definition = template("GroupInput",number,field).replace("@params",params).replace("@call",call)
    return definition, "(" + args.replace("UnitGroupUnit(", "UMSE50_Unit"+number+"(", 1), event


def _verify(stream,ends,rows,recipe,prefix,event,description):
    entries = [r.split("\t") for r in rows if r.startswith(recipe+"50\t")]
    claimed = {r.split("\t")[2] for r in rows if r.startswith("Supported\ttrigger\t")
               and description in r}
    if not entries and not claimed:
        if any(name.removeprefix(prefix+"_Listen").isdigit() for name in matching_names(stream, prefix+"_Listen")):
            raise ValueError("Unreported key observer")
        return
    words = [t.text for t in stream]
    packed = "".join(words)
    phases = snapshot_phases(words,ends)
    if len(claimed)!=len(entries) or sum(w.startswith(prefix+"_Listen") for w in words)!=2*len(entries):
        raise ValueError("Incomplete key binding inventory")
    for _,kind,field,callback,number,args in entries:
        wrapper = prefix+"_Listen"+number
        actual=args
        definition=template(recipe+"50",number,field)
        registration=event
        effect=False
        if recipe=="UnitInput":
            getter=prefix+"_Unit"+number
            if words.count(getter)!=2:
                raise ValueError(f"Unverified startup selector {field}")
            if args.startswith(("TriggerAddEventUnitGainLevel(", "TriggerAddEventUnitDamaged(")):
                registration = args.split("(", 1)[0]
                effect = registration == "TriggerAddEventUnitDamaged"
                if effect:
                    value = r"(?:c_\w+|-?[0-9]+)"
                    tail = rf"null,{value},{value},EventUnitDamageEffect\(\)"
                    params = ",int damageKind,int side,string effectName"
                    call = "TriggerAddEventUnitDamaged(handler,selector,damageKind,side,effectName)"
                    source = "EventUnitDamageEffect()"
                    definition = template("EffectInput",number,field)
                else:
                    tail = r"UnitRefFromUnit\(EventUnit\(\)\)"
                    params = ""
                    call = "TriggerAddEventUnitGainLevel(handler,selector)"
                    source = "EventUnit()"
                if not re.fullmatch(registration + r"\(" + re.escape(field) + "," + tail + r"\)", args):
                    raise ValueError(f"Unverified startup filter {field}")
                if not any(r.startswith(f"Supported\ttrigger\t{field}\tSingle startup binding {callback}, {registration}.")
                           and description in r for r in rows):
                    raise ValueError(f"Incorrect unit filter registration {field}")
                definition = definition.replace("@params",params).replace("@call",call)
                actual = args[len(registration):].replace(source,getter+"()")
            elif args.startswith("TriggerAddEvent"):
                definition,actual,registration=_group_input(field,number,args)
                if not any(r.startswith(f"Supported\ttrigger\t{field}\tSingle startup binding {callback}, {registration}.")
                           and description in r for r in rows):
                    raise ValueError(f"Incorrect group input registration {field}")
            elif re.fullmatch(r"\("+re.escape(field)+r",UnitRefFromUnit\(EventUnit\(\)\),RegionFromId\([0-9]+\),(?:true|false)\)",args):
                definition=definition.replace("@params",",region area,bool enters").replace("@call",
                    "UMSX_TriggerAddEventUnitRegion(handler,selector,area,enters)")
                actual=args.replace("EventUnit()",getter+"()")
            else:
                raise ValueError(f"Unverified startup selector {field}")
        elif ",EventKeyPressed()," not in args:
            raise ValueError(f"Missing startup key selector {field}")
        if (kind!="trigger" or field not in claimed or not number.isdecimal() or
                words.count(wrapper)!=2 or packed.count(compact(definition))!=1 or
                packed.count(wrapper+actual+";")!=1 or not actual.startswith("("+field+",") or
                any(event_name+"("+field+"," in packed
                    for event_name in ((*_GROUP_EVENTS, registration) if recipe=="UnitInput" else (registration,)))):
            raise ValueError(f"Unverified startup key registration {field}")
        claimed.remove(field)
        key = 'k="'+binding_key(field,kind)+'";'
        owner = galaxy("CheckPermanentTrigger").replace("@field",field).replace("@callback",callback)
        save = key+compact(owner.replace("@error","UMS.Block"))+compact(template("EffectInputSave" if effect else recipe+"Save50",number,field))
        check = key+compact(template("EffectInputCheck" if effect else recipe+"Check50",number,field))
        if (phases.get("UMS_AutoSave","").count(save)!=1 or
                phases.get("UMS_AutoCheckFields","").count(check)!=1):
            raise ValueError(f"Unverified startup key snapshot {field}")
