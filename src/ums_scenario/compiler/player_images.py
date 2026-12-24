"""Prove the two handoffs of a player-indexed window before owning its lifetime."""
from collections import Counter
import re

from ..presentation import binding_key
from ..templates import galaxy


def certify(plans, scripts, rows, persistent, callbacks, blocked, checks, report):
    fields = {name:(kind,dims) for name,kind,dims in rows}
    counts = Counter(item[0] for item in persistent.values())
    result = {}
    if scripts.include_names.intersection({"DialogDestroy","DialogDestroyAll","DialogControlDestroy",
                                           "DialogControlDestroyAll","DialogLastCreated","DialogControlLastCreated"}):
        return result
    for trigger,callback,seat,parent,child,args in plans:
        if (callbacks.get(trigger)!=callback or counts[callback]!=1 or trigger not in persistent or
                persistent[trigger][1]!=["TriggerAddEventMapInit"] or
                scripts.include_names.intersection({trigger,callback,parent,child})):
            continue
        if any(re.fullmatch(r"k|mask|p|i[0-9]+|slot[0-9]+",name) for name in (parent,child)):
            continue
        panel=parent+"[i0]"
        image=child+"[i0]"
        if panel in blocked or image in blocked or panel not in fields:
            continue
        kind,dims=fields[panel]
        if kind!="Dialog" or len(dims)!=1 or fields.get(image)!=("Control",dims):
            continue
        size=str(dims[0][1])
        if not size.isdecimal() or not 2<=int(size)<=16:
            continue
        expected=((f"{parent}[{seat}]",False),(f"{child}[{seat}]",True))
        workers=[(n,edges) for n,(name,edges) in scripts.staged_bindings.items() if name==trigger]
        if len(workers)!=1 or workers[0][1]!=expected:
            continue
        window_key=binding_key(panel,"Dialog")
        result[panel]=(image,tuple(args))
        checks.append(galaxy("PlayerImageCheck").replace("@width",size).replace("@window",window_key))
        report.append(f"PlayerImage\t{panel}\t{image}\tUMSW_Run{workers[0][0]}\t{seat}\t{size}")
    return result


def emit(pairs, panel, save):
    image,args=pairs[panel]
    template=galaxy("PlayerImageSave" if save else "PlayerImagePrepare")
    return (template.strip().replace("@panel",panel).replace("@image",image)
            .replace("@childKey",binding_key(image,"Control")).replace("@args",",".join(args)))
