"""Cross-check startup key observers and bank phases in the packed script."""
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
    entries = [r.split("\t") for r in rows if r.startswith("KeyInput50\t")]
    claimed = {r.split("\t")[2] for r in rows if r.startswith("Supported\ttrigger\t")
               and "Observed key checked before restore." in r}
    if not entries and not claimed:
        if any(t.text.startswith("UMSK50_Listen") and t.text.removeprefix("UMSK50_Listen").isdigit() for t in stream):
            raise ValueError("Unreported key observer")
        return
    words = [t.text for t in stream]
    packed = "".join(words)
    phases = snapshot_phases(words,ends)
    if len(claimed)!=len(entries) or sum(w.startswith("UMSK50_Listen") for w in words)!=2*len(entries):
        raise ValueError("Incomplete key binding inventory")
    for _,kind,field,callback,number,args in entries:
        wrapper = "UMSK50_Listen"+number
        if (kind!="trigger" or field not in claimed or not number.isdecimal() or
                words.count(wrapper)!=2 or packed.count(compact(template("KeyInput50",number,field)))!=1 or
                packed.count(wrapper+args+";")!=1 or not args.startswith("("+field+",") or
                ",EventKeyPressed()," not in args or "TriggerAddEventKeyPressed("+field+"," in packed):
            raise ValueError(f"Unverified startup key registration {field}")
        claimed.remove(field)
        key = 'k="'+binding_key(field,kind)+'";'
        owner = galaxy("CheckPermanentTrigger").replace("@field",field).replace("@callback",callback)
        save = key+compact(owner.replace("@error","UMS.Block"))+compact(template("KeyInputSave50",number,field))
        check = key+compact(template("KeyInputCheck50",number,field))
        if (phases.get("UMS_AutoSave","").count(save)!=1 or
                phases.get("UMS_AutoCheckFields","").count(check)!=1):
            raise ValueError(f"Unverified startup key snapshot {field}")
