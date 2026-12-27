"""Inspect the actual packed call sequence and both checkpoint phases."""
from ..compiler.named_inputs import EVENT, inventory, resolver, template
from ..presentation import binding_key
from ..templates import galaxy
from .key_inputs import compact, snapshot_phases


def verify(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("NamedInput50\t")]
    claimed = {r.split("\t")[2] for r in rows if r.startswith(("Supported\ttrigger\t","Partial\ttrigger\t"))
               and "Ordered region identities checked before restore." in r}
    if not entries and not claimed:
        if any(t.text=="UMSN50_Id" for t in stream):
            raise ValueError("Unreported region observer")
        return
    words = [t.text for t in stream]
    packed = "".join(words)
    phases = snapshot_phases(words,ends)
    if len(entries)!=len(claimed):
        raise ValueError("Incomplete named region inventory")
    for _,kind,field,callback,number,size,digest,indices in entries:
        ids = tuple(map(int,indices.split(",")))
        wrapper = "UMSN50_Read"+number
        if (kind!="trigger" or field not in claimed or not number.isdecimal() or
                not 0<int(size)<=80 or words.count(wrapper)!=int(size)+1 or
                packed.count(compact(resolver(ids)))!=1 or
                packed.count(compact(template("NamedInput50",number,field,size)))!=1):
            raise ValueError(f"Unverified named region observer {field}")
        claimed.remove(field)
        items = []
        for i,word in enumerate(words):
            if word not in (EVENT,"UMSX_"+EVENT) or words[i+1:i+3]!=["(",field]:
                continue
            args = words[i+3:i+18]
            if (args[:9]!=[",","null",",",wrapper,"(",field,",","RegionFromName","("]
                    or args[10:13]!=[")",")",","] or args[13] not in ("true","false")
                    or args[14]!=")" or words[i+18]!=";"):
                raise ValueError(f"Damaged region registration {field}")
            items.append((args[9],args[13]))
        if len(items)!=int(size) or inventory(items)!=digest:
            raise ValueError(f"Region registration order changed {field}")
        key = 'k="'+binding_key(field,kind)+'";'
        owner = galaxy("CheckPermanentTrigger").replace("@field",field).replace("@callback",callback)
        save = key+compact(owner.replace("@error","UMS.Block"))+compact(template("NamedInputSave50",number,field,size))
        check = key+compact(template("NamedInputCheck50",number,field,size))
        if (phases.get("UMS_AutoSave","").count(save)!=1 or
                phases.get("UMS_AutoCheckFields","").count(check)!=1):
            raise ValueError(f"Unverified startup region snapshot {field}")
