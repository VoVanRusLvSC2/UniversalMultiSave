"""Prove the two handoffs of a player-indexed window before owning its lifetime."""
from collections import Counter
import re

from ..presentation import binding_key
from ..templates import galaxy


def placement(image, size):
    return (galaxy("PlayerPlacement50").replace("@key",binding_key(image,"Control"))
            .replace("@width",str(size)).replace("@array",image.removesuffix("[i0]")))


def certify(plans, scripts, rows, persistent, callbacks, blocked, checks, report, lines, handoffs=None, readback=None):
    fields = {name:(kind,dims) for name,kind,dims in rows}
    counts = Counter(item[0] for item in persistent.values())
    result = {}
    if scripts.include_names.intersection({"DialogDestroy","DialogDestroyAll","DialogControlDestroy",
                                           "DialogControlDestroyAll","DialogLastCreated","DialogControlLastCreated"}):
        return result
    cases=[]
    seen=[]
    effects = {}
    from . import player_history
    for trigger,callback,seat,parent,child,args,group,writes,*mode in plans:
        positioned = "DialogControlSetPosition" in writes
        if positioned and (readback is None or child in {"i","p","q","id","anchor","x","y","mask","k","pos","error","verify"}):
            continue
        delayed = mode == ["delayed"]
        if delayed:
            mode = []
        if scripts.include_names.intersection(writes):
            continue
        if (callbacks.get(trigger)!=callback or counts[callback]!=1 or trigger not in persistent or
                persistent[trigger][1]!=["TriggerAddEventMapInit"] or
                scripts.include_names.intersection({trigger,callback,parent,child})):
            continue
        if any(re.fullmatch(r"k|mask|p|i[0-9]+|slot[0-9]+",name) for name in (parent,child)):
            continue
        panel=parent+"[i0]"
        image=child+"[i0]"
        if mode:
            if not player_history.eligible(parent,child,fields,blocked,report,handoffs,readback):
                continue
            panel=player_history.storage(parent,"Dialog")+"[i0]"
            image=player_history.storage(child,"Control")+"[i0]"
            dims=(("i0","16"),)
        else:
            if panel in blocked or image in blocked or panel not in fields:
                continue
            kind,dims=fields[panel]
            if kind!="Dialog" or len(dims)!=1 or fields.get(image)!=("Control",dims):
                continue
        size=str(dims[0][1])
        if not size.isdecimal() or not 2<=int(size)<=16:
            continue
        expected=((f"{parent}[{seat}]",False),(f"{child}[{seat}]",True))
        if mode:
            expected=((parent,False),(child,True))
        workers=[(n,edges) for n,(name,edges) in scripts.staged_bindings.items() if name==trigger]
        if len(workers)!=1 or workers[0][1]!=expected:
            continue
        owner=workers[0][0]
        steps,slots=getattr(scripts.staged_bindings,"frames",{}).get(owner,((),{}))
        cursor=slots.get(seat,"").removeprefix("uwData")
        audience=slots.get(group,"").removeprefix("uwData")
        if (len(steps)!=2 or not 0<steps[0]<steps[1] or
                not re.fullmatch(r"int[1-9][0-9]*",cursor) or
                not re.fullmatch(r"playergroup[1-9][0-9]*",audience)):
            continue
        if delayed and steps[0] < 2:
            continue
        if mode:
            player_history.bind(parent,child,panel,image,owner,seat,writes,rows,report,
                                handoffs,checks,readback,lines)
        window_key=binding_key(panel,"Dialog")
        seen.append(f"    bool seen{owner}=false;")
        cases.append(galaxy("PlayerFrameCase").replace("@initial",galaxy("PlayerFrameInitial49") if delayed else "").replace("@owner",str(owner)).replace("@width",size)
                     .replace("@panelStep",str(steps[0])).replace("@imageStep",str(steps[1]))
                     .replace("@cursor",cursor).replace("@group",audience).replace("@panelKey",window_key))
        result[panel]=(image,tuple(args))
        effects[panel]=writes
        if positioned:
            fn="UMSF50_PlayerPlacement"+binding_key(image,"Control")
            lines.append(placement(image,size))
            checks.append(f"    if (!{fn}(false)) {{ return false; }}")
            readback.append(f"    if (!{fn}(true)) {{ return false; }}")
        checks.append(galaxy("PlayerImageCheck").replace("@width",size).replace("@window",window_key)
                      .replace("@modal",args[-1]).replace("@image",binding_key(image,"Control")))
        report.append(f"PlayerImage\t{panel}\t{image}\tUMSW_Run{workers[0][0]}\t{seat}\t{size}")
    if cases:
        from ..verification.ui_contracts import describe_player_images
        describe_player_images(report, result, effects)
        from .frames import CAPACITY
        lines.append(galaxy("PlayerPanel"))
        lines.append(galaxy("PlayerImageRoster"))
        lines.append(galaxy("PlayerFrameCheck").replace("@capacity",str(CAPACITY)).replace("@seen","\n".join(seen))
                     .replace("@cases","\n".join(cases)))
        checks.append("        if (!UMSF48_PlayerFrames()) { return false; }")
    return result


def emit(pairs, panel, save):
    image,args=pairs[panel]
    template=galaxy("PlayerImageSave" if save else "PlayerImagePrepare")
    return (template.strip().replace("@panel",panel).replace("@image",image)
            .replace("@childKey",binding_key(image,"Control")).replace("@args",",".join(args)))
