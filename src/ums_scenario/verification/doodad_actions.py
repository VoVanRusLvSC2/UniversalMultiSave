"""Verify the placed actor journal in the packed Galaxy source."""
from collections import Counter
import re

from ..analysis.doodad_actions import valid_tint, validation, validation_calls
from ..parser.lexer import tokens
from ..templates import galaxy


def _require_once(words, fragment):
    expected = [t.text for t in tokens(fragment)]
    positions = [i for i, word in enumerate(words) if word==expected[0]
                 and words[i:i+len(expected)]==expected]
    if len(positions)!=1:
        raise ValueError("Missing or repeated placement code")
    return positions[0]


def _verify_tint(stream, replay, rows, visited):
    records = [row.split("\t") for row in rows if row.startswith("DoodadTint50\t")]
    words = [t.text for t in stream]
    if not records and "UMSD47_Tint" not in words:
        return
    if len(records)!=1 or len(records[0])!=2 or not replay:
        raise ValueError("Missing placed tint evidence")
    entries = {}
    if records[0][1]!="-":
        for item in records[0][1].split(";"):
            key, value = item.split(":")
            if key in entries or key not in visited or not valid_tint(value):
                raise ValueError("Invalid placed tint baseline")
            entries[key]=value
    if entries:
        table = "\n".join(f'    if (placed=={key}) {{ return "{value}"; }}' for key,value in entries.items())
        _require_once(words, galaxy("PlacementTint49").replace("@overrides",table))
    elif "UMSD49_PlacementTint" in words:
        raise ValueError("Unreported placed tint baseline")
    _require_once(words, galaxy("DoodadTint"))
    reset = galaxy("ResetPlacementTint49") if entries else ""
    body = words[replay[0]:replay[1]]
    save = _require_once(body, galaxy("DoodadTintSave"))
    restore = _require_once(body, galaxy("DoodadTintLoad").replace("@resetTint",reset))
    if not save < restore:
        raise ValueError("Placed tint replay before validation")


def _verify_preflight(stream, rows, visited, moves, restored, height_rows):
    actions = [line.split("\t")[1:] for line in rows if line.startswith("DoodadJournal50\t")]
    if len(actions)!=1 or len(actions[0])!=1 or not actions[0][0].isdecimal():
        raise ValueError("Missing or invalid placement journal")
    tints = [line.split("\t")[1:] for line in rows if line.startswith("DoodadTint50\t")]
    keys = [m.groups() for t in stream if t.kind=="string"
            and (m:=re.fullmatch(r'"(UMS[.]DD47[.][0-9a-f]{12}[.])(\d+)"',t.text))]
    if len({prefix for prefix,_ in keys})!=1 or Counter(k for _,k in keys)!=Counter(visited):
        raise ValueError("Inconsistent placement namespace")
    words = [t.text for t in stream]
    check = validation(int(actions[0][0]), tint=bool(tints), colors=tints and tints[0]!=["-"],
                       heights=height_rows and height_rows[0][-1]!="-")
    prefix = keys[0][0]
    _require_once(words, check.replace("UMS.DD47.",prefix))
    # Verify the complete dispatch, including all targets and their ordering.
    ordered = sorted(visited, key=int)
    guard = validation_calls(ordered, moves)
    position = [f"UMSD47_Position({restored[k]});" for k in sorted(restored,key=int)]
    replay = [f"UMSD47_One({k},save);" for k in ordered]
    _require_once(words,"\n".join(["void UMSD47_IO(bool save) {",guard,*position,*replay,"}"]))
    _require_once(words, 'void UMSD47_One(int placed,bool save) { int action; doodad site; string k; fixed amount; k="'+prefix+'"+IntToString(placed);')
    return prefix


def verify_doodad_actions(stream, ends, rows):
    claims = [line.split("\t") for line in rows if line.startswith("EstimatedDoodad\t")]
    if not claims:
        if any(t.text=="UMSD47_IO" for t in stream):
            raise ValueError("Missing placed action inventory")
        return
    if len(claims) != 1 or len(claims[0]) < 3:
        raise ValueError("Malformed doodad projection report")
    actions = int(claims[0][1])
    placements = int(claims[0][2].split()[0])
    height_rows=[line.split("\t") for line in rows if line.startswith("DoodadHeight50\t")]
    heights=[]
    moves=[]
    restored={}
    motion_rows=[line.split("\t") for line in rows if line.startswith("DoodadPosition50\t")]
    sites = 0
    replay = None
    replay_end = -1
    io_end = -1
    visited = set()
    callbacks = Counter()
    for i, t in enumerate(stream[:-2]):
        if not t.text.startswith("UMSD47_") or stream[i+1].text != "(":
            continue
        end = ends[i+1]
        if t.text=="UMSD47_IO" and stream[end+1].text=="{":
            io_end=ends[end+1]
        if t.text=="UMSD47_One" and stream[end+1].text=="{":
            if replay:
                raise ValueError("Duplicate placement replay")
            replay_end=ends[end+1]
            replay=(end+1,replay_end)
        if stream[end+1].text != ";" or i<replay_end:
            continue
        if t.text in ("UMSD47_Animation", "UMSD47_Height", "UMSD47_Tint"):
            sites += 1
            if t.text=="UMSD47_Height" and stream[i+2].text=="DoodadFromId":
                arg=[u.text for u in stream[i+2:end]]
                if len(arg)<6 or arg[1]!="(" or not arg[2].isdecimal() or arg[3:5]!=[")",","]:
                    raise ValueError("Malformed literal height placement")
                heights.append(arg[2])
        elif t.text=="UMSD47_Move" and stream[i+2].text=="DoodadFromId":
            if stream[i+3].text!="(" or stream[i+5].text!=")" or stream[i+6].text!=",":
                raise ValueError("Malformed position placement")
            moves.append(stream[i+4].text)
            sites+=1
        elif t.text=="UMSD47_Position":
            key=stream[i+2].text
            if i>=io_end or key in restored:
                raise ValueError("Duplicate position replay")
            restored[key]="".join(u.text for u in stream[i+2:end])
        elif t.text == "UMSD47_IO":
            callbacks[tuple(v.text for v in stream[i+2:end])] += 1
        elif t.text == "UMSD47_One":
            args = tuple(v.text for v in stream[i+2:end])
            if i>=io_end or len(args) != 3 or args[1:] != (",","save") or args[0] in visited:
                raise ValueError("Invalid or duplicate doodad placement")
            visited.add(args[0])
    if (sites != actions or len(visited) != placements or
            callbacks != Counter({("true",):1, ("false",):1})):
        raise ValueError("Missing doodad action, placement or lifecycle callback")
    _verify_tint(stream, replay, rows, visited)
    prefix = _verify_preflight(stream, rows, visited, moves, restored, height_rows)
    if moves or motion_rows or restored:
        if len(motion_rows)!=1 or len(motion_rows[0])!=3:
            raise ValueError("Missing position proof")
        _,direct,defaults=motion_rows[0]
        if Counter(moves)!=Counter(direct.split(",")) or not set(moves)<=visited:
            raise ValueError("Wrong movement placement")
        for entry in defaults.split(","):
            key,x,y=entry.split(":")
            if key not in moves or restored.pop(key,None)!=f"{key},{x},{y},save":
                raise ValueError("Wrong position default")
        if restored or set(moves)!={e.split(":")[0] for e in defaults.split(",")}:
            raise ValueError("Incomplete movement replay")
        words=[t.text for t in stream]
        for helper in ("DoodadMove50","DoodadPosition50"):
            expected=[t.text for t in tokens(galaxy(helper).replace("UMS.DD47.",prefix))]
            if sum(words[i:i+len(expected)]==expected for i,w in enumerate(words) if w==expected[0])!=1:
                raise ValueError("Missing movement helper "+helper)
    if heights or height_rows or any(t.text=="UMSD47_PlacementHeight" for t in stream):
        if len(height_rows)!=1 or len(height_rows[0])!=3:
            raise ValueError("Missing doodad height evidence")
        _,direct,defaults=height_rows[0]
        if Counter(heights)!=Counter(direct.split(",") if direct!="-" else []) or not set(heights)<=visited:
            raise ValueError("Wrong literal height placement")
        words=[t.text for t in stream]
        if defaults=="-":
            if "UMSD47_PlacementHeight" in words:
                raise ValueError("Unreported height defaults")
            return
        table={}
        for pair in defaults.split(","):
            key,z=pair.split(":")
            if key not in visited or key in table or not re.fullmatch(r"-?\d{1,6}(?:[.]\d{1,6})?",z):
                raise ValueError("Invalid placement height")
            table[key]=z
        entries="\n".join(f'    if (placed=={key}) {{ return "{z}"; }}' for key,z in table.items())
        for part in (galaxy("PlacementHeight50").replace("@defaults",entries),galaxy("ResetPlacementHeight50")):
            expected=[t.text for t in tokens(part)]
            if sum(words[i:i+len(expected)]==expected for i,w in enumerate(words) if w==expected[0])!=1:
                raise ValueError("Changed placement height fallback")
