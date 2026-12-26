"""Capture absolute height and closed animation commands for placed map records."""
from bisect import bisect_left
import hashlib
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..presentation import presentation_token
from ..templates import galaxy


def placement_tints(folder, ids):
    """Only explicit, unambiguous placement overrides have a known baseline."""
    import re
    import xml.etree.ElementTree as ET
    if not folder or not (folder/"Objects").is_file():
        return {}
    try:
        root = ET.parse(folder/"Objects").getroot()
    except (ET.ParseError, OSError):
        return {}
    wanted = set(ids)
    seen, colors = set(), {}
    for node in root.iter("ObjectDoodad"):
        raw = node.get("Id", "")
        if not raw.isdecimal() or len(raw)>10 or int(raw) not in wanted:
            continue
        key = int(raw)
        if key in seen:
            colors.pop(key, None)
            continue
        seen.add(key)
        value = node.get("TintColor", "")
        match = re.fullmatch(r"([0-9]{1,3}),([0-9]{1,3}),([0-9]{1,3}) ([0-9]{1,3}(?:[.][0-9]{1,6})?)", value)
        if match and max(map(int,match.groups()[:3]))<=255:
            colors[key] = value
    return colors


def project(code, runtime, identities, lifecycle, folder=None):
    ids=sorted({n for n in identities if type(n) is int and 0<n<=2147483647})
    if not ids or "UMSD47_" in code+runtime or "ActorFromDoodad" not in code+runtime:
        return code,runtime,""
    start=code.find("// Global Structures",max(0,code.find("void libA55E0401_InitLib (")))
    if start<0:
        return code,runtime,""
    tail=code[start:]
    # Managed waits move the original body into a worker before this pass.
    # Parse the complete namespace once, retaining both source boundaries.
    boundary=len(tail)+1
    source=_parser_input(tail+"\n"+runtime)
    vm,_=_worker_parser()
    sites=json.loads(vm.get("umsDoodadActions")(source))
    if not sites:
        return code,runtime,""
    # The parser reports UTF-16 code-unit offsets, including astral characters.
    extra=[]
    for i,c in enumerate(source):
        if ord(c)>65535:
            extra.append(i+len(extra))
    offset=lambda pos:pos-bisect_left(extra,pos)
    changes=[]
    actions={}
    for begin,end,site,kind,values in sites:
        if kind=="A":
            sample=["ActorFromDoodad(DoodadFromId(1))",*values]
            if not presentation_token("libNtve_gf_PlayAnimation",sample):
                continue
            command=", ".join(values)
            number=actions.setdefault(command,len(actions)+1)
            call=f"UMSD47_Animation({site},{number})"
        elif kind=="T":
            call=f"UMSD47_Tint({site},{values[0]},{values[1]})"
        else:
            call=f"UMSD47_Height({site},{values[0]})"
        changes.append((offset(begin),offset(end),call))
    if not changes:
        return code,runtime,""
    for begin,end,call in sorted(changes,reverse=True):
        if begin>=boundary:
            runtime=runtime[:begin-boundary]+call+runtime[end-boundary:]
        elif end<=len(tail):
            tail=tail[:begin]+call+tail[end:]
        else:
            raise ValueError("Doodad action crosses generated source boundary")
    # Compile a closed dispatch table. Never execute an actor command from a bank.
    play="\n".join(f"    if (action=={i}) {{ libNtve_gf_PlayAnimation(ActorFromDoodad(site),{cmd}); }}"
                   for cmd,i in actions.items())
    lookup="\n".join(f'    if (site==DoodadFromId({i})) {{ return "UMS.DD47.{i}"; }}' for i in ids)
    calls="\n".join(f"    UMSD47_One({i},save);" for i in ids)
    hooks=galaxy("DoodadActions").replace("@lookup",lookup)
    io=galaxy("DoodadReplay").replace("@actions",str(len(actions))).replace("@ids",calls)
    tint=any(kind=="T" for _,_,_,kind,_ in sites)
    if tint:
        hooks+="\n"+galaxy("DoodadTint")
    io=io.replace("@saveTint",galaxy("DoodadTintSave") if tint else "")
    io=io.replace("@loadTint",galaxy("DoodadTintLoad") if tint else "")
    io=io.replace("@hasTint",' || UMS_LoadBool(k+"T")' if tint else "")
    colors = placement_tints(folder,ids) if tint else {}
    if colors:
        overrides = "\n".join(f'    if (placed=={key}) {{ return "{colors[key]}"; }}' for key in sorted(colors))
        io = galaxy("PlacementTint49").replace("@overrides",overrides)+"\n"+io
        io = io.replace("@resetTint",galaxy("ResetPlacementTint49"))
    else:
        io = io.replace("@resetTint","")
    prefix="UMS.DD47."+hashlib.sha256((play+(json.dumps(colors,sort_keys=True) if colors else "")).encode()).hexdigest()[:12]+"."
    hooks=hooks.replace("UMS.DD47.",prefix).replace("@play",play)
    io=io.replace("UMS.DD47.",prefix).replace("@play",play)
    lifecycle.capture.append("UMSD47_IO(true);")
    lifecycle.restore.append("UMSD47_IO(false);")
    note=f"EstimatedDoodad\t{len(changes)}\t{len(ids)} verified placement IDs\tObserved placement actions only. Phase and prior unobserved values unavailable.\n"
    return code[:start]+hooks+"\n"+tail, runtime+"\n"+io, note
