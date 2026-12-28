"""Capture absolute height and closed animation commands for placed map records."""
from bisect import bisect_left
import hashlib
import json

from ..frontend.recovery_ast import _parser_input, _worker_parser
from ..presentation import presentation_token
from ..templates import galaxy


def placement_records(folder, ids):
    """A duplicate ID makes all placement defaults ambiguous."""
    import xml.etree.ElementTree as ET
    if not folder or not (folder/"Objects").is_file():
        return {}
    try:
        root = ET.parse(folder/"Objects").getroot()
    except (ET.ParseError, OSError):
        return {}
    wanted = set(ids)
    seen, records = set(), {}
    for node in root.iter("ObjectDoodad"):
        raw = node.get("Id", "")
        if not raw.isdecimal() or len(raw)>10 or int(raw) not in wanted:
            continue
        key = int(raw)
        if key in seen:
            records.pop(key, None)
            continue
        seen.add(key)
        records[key] = node
    return records


def placement_coordinates(folder, ids):
    """Use only the original XML Z coordinate. Never synthesize a default of zero."""
    import re
    result = {}
    for key,node in placement_records(folder, ids).items():
        xyz = node.get("Position", "").split(",")
        if len(xyz)!=3 or not all(re.fullmatch(r"-?(?:0|[1-9][0-9]{0,5})(?:[.][0-9]{1,6})?", v) for v in xyz):
            continue
        if all(abs(float(v)) < 524288 for v in xyz):
            result[key] = tuple(xyz)
    return result


def placement_heights(folder, ids):
    return {i:xyz[2] for i,xyz in placement_coordinates(folder, ids).items()}


def valid_tint(value):
    import re
    match = re.fullmatch(r"([0-9]{1,3}),([0-9]{1,3}),([0-9]{1,3}) ([0-9]{1,3}(?:[.][0-9]{1,6})?)", value)
    return bool(match and max(map(int, match.groups()[:3]))<=255)


def placement_tints(folder, ids):
    colors = {}
    for key,node in placement_records(folder, ids).items():
        value = node.get("TintColor", "")
        if valid_tint(value):
            colors[key] = value
    return colors


def validation(actions, *, tint, colors, heights):
    check = galaxy("DoodadTintCheck50") if tint else ""
    tint_reset = 'DataTableValueExists(true,k+"C") && UMSD49_PlacementTint(placed)!=""'
    height_reset = 'DataTableValueExists(true,k+"Z") && UMSD47_PlacementHeight(placed)!=""'
    return (galaxy("DoodadValidate50").replace("@actions", str(actions))
            .replace("@checkTint", check).replace("@tintReset", tint_reset if colors else "false")
            .replace("@heightReset", height_reset if heights else "false"))


def validation_calls(ids, moves):
    moving = set(moves)
    checks = [f'        if (!UMSD50_Valid({i},{str(i in moving).lower()})) {{ return; }}' for i in ids]
    return "\n".join(["    if (!save) {", *checks, "    }"])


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
    direct = []
    moves = []
    coordinates = placement_coordinates(folder, ids) if any(s[3] in ("XY","Z") for s in sites) else {}
    for begin,end,site,kind,values,*literal in sites:
        if literal:
            if literal[0] not in ids:
                continue
            if kind=="XY":
                if literal[0] not in coordinates:
                    continue
                moves.append(literal[0])
            else:
                direct.append(literal[0])
        if kind=="A":
            sample=["ActorFromDoodad(DoodadFromId(1))",*values]
            if not presentation_token("libNtve_gf_PlayAnimation",sample):
                continue
            command=", ".join(values)
            number=actions.setdefault(command,len(actions)+1)
            call=f"UMSD47_Animation({site},{number})"
        elif kind=="XY":
            call=f"UMSD47_Move({site},{values[0]},{values[1]})"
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
    tint=any(site[3]=="T" for site in sites)
    if tint:
        hooks+="\n"+galaxy("DoodadTint")
    io=io.replace("@saveTint",galaxy("DoodadTintSave") if tint else "")
    io=io.replace("@loadTint",galaxy("DoodadTintLoad") if tint else "")
    io=io.replace("@tintTarget", ' || UMS_LoadBool(k+"T")' if tint else "")
    colors = placement_tints(folder,ids) if tint else {}
    if colors:
        overrides = "\n".join(f'    if (placed=={key}) {{ return "{colors[key]}"; }}' for key in sorted(colors))
        io = galaxy("PlacementTint49").replace("@overrides",overrides)+"\n"+io
        io = io.replace("@resetTint",galaxy("ResetPlacementTint49"))
    else:
        io = io.replace("@resetTint","")
    positions = ""
    if moves:
        hooks+="\n"+galaxy("DoodadMove50")
        # A move is applied only to its own placement. No command text or
        # placement ID is deserialized from a bank.
        targets = sorted(set(moves))
        positions = "\n".join(f"    UMSD47_Position({i},{coordinates[i][0]},{coordinates[i][1]},save);" for i in targets)
        io = galaxy("DoodadPosition50") + "\n" + io
    io = io.replace("@positions",positions)
    heights = {i:xyz[2] for i,xyz in coordinates.items()} if any(site[3]=="Z" for site in sites) else {}
    if heights:
        defaults = "\n".join(f'    if (placed=={key}) {{ return "{z}"; }}' for key,z in sorted(heights.items()))
        io = galaxy("PlacementHeight50").replace("@defaults",defaults)+"\n"+io
        io = io.replace("@resetHeight",galaxy("ResetPlacementHeight50"))
    else:
        io = io.replace("@resetHeight","")
    checks = validation(len(actions), tint=tint, colors=colors, heights=heights)
    io = io.replace("@validationBody", checks)
    io = io.replace("@validate", validation_calls(ids, moves))
    prefix="UMS.DD47."+hashlib.sha256((play+(json.dumps(colors,sort_keys=True) if colors else "")).encode()).hexdigest()[:12]+"."
    hooks=hooks.replace("UMS.DD47.",prefix).replace("@play",play)
    io=io.replace("UMS.DD47.",prefix).replace("@play",play)
    lifecycle.capture.append("UMSD47_IO(true);")
    lifecycle.restore.append("UMSD47_IO(false);")
    note=f"EstimatedDoodad\t{len(changes)}\t{len(ids)} verified placement IDs\tObserved placement actions only. Phase and prior unobserved values unavailable.\n"
    note+=f"DoodadJournal50\t{len(actions)}\n"
    if tint:
        defaults = ";".join(f"{key}:{value}" for key,value in sorted(colors.items())) or "-"
        note+=f"DoodadTint50\t{defaults}\n"
    if moves:
        origin=",".join(f"{i}:{coordinates[i][0]}:{coordinates[i][1]}" for i in targets)
        note+=f"DoodadPosition50\t{','.join(map(str,sorted(moves)))}\t{origin}\n"
    if direct or heights:
        sites_csv=",".join(map(str,sorted(direct))) or "-"
        z_csv=",".join(f"{key}:{z}" for key,z in sorted(heights.items())) or "-"
        note+=f"DoodadHeight50\t{sites_csv}\t{z_csv}\n"
    return code[:start]+hooks+"\n"+tail, runtime+"\n"+io, note
