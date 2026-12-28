"""Cross-check startup key observers and bank phases in the packed script."""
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
    _verify(stream,ends,rows,"UnitInput","UMSE50","TriggerAddEventUnitRegion","Null startup unit selector checked before restore.")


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
        if recipe=="UnitInput":
            getter=prefix+"_Unit"+number
            if (words.count(getter)!=2 or not args.startswith("("+field+",UnitRefFromUnit(EventUnit()),RegionFromId(")
                    or not args.endswith((",true)",",false)"))):
                raise ValueError(f"Unverified startup selector {field}")
            actual=args.replace("EventUnit()",getter+"()")
        elif ",EventKeyPressed()," not in args:
            raise ValueError(f"Missing startup key selector {field}")
        if (kind!="trigger" or field not in claimed or not number.isdecimal() or
                words.count(wrapper)!=2 or packed.count(compact(template(recipe+"50",number,field)))!=1 or
                packed.count(wrapper+actual+";")!=1 or not args.startswith("("+field+",") or
                event+"("+field+"," in packed):
            raise ValueError(f"Unverified startup key registration {field}")
        claimed.remove(field)
        key = 'k="'+binding_key(field,kind)+'";'
        owner = galaxy("CheckPermanentTrigger").replace("@field",field).replace("@callback",callback)
        save = key+compact(owner.replace("@error","UMS.Block"))+compact(template(recipe+"Save50",number,field))
        check = key+compact(template(recipe+"Check50",number,field))
        if (phases.get("UMS_AutoSave","").count(save)!=1 or
                phases.get("UMS_AutoCheckFields","").count(check)!=1):
            raise ValueError(f"Unverified startup key snapshot {field}")
