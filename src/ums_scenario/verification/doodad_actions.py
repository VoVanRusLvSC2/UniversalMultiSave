"""Verify the placed actor journal in the packed Galaxy source."""
from collections import Counter
import re

from ..parser.lexer import tokens
from ..templates import galaxy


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
            replay_end=ends[end+1]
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
        # Derive the journal namespace from the lookup entries rather than
        # accepting a different table name in the replay code.
        keys=[m.groups() for t in stream if t.kind=="string"
              and (m:=re.fullmatch(r'"(UMS[.]DD47[.][0-9a-f]{12}[.])(\d+)"',t.text))]
        if len({prefix for prefix,_ in keys})!=1 or Counter(k for _,k in keys)!=Counter(visited):
            raise ValueError("Inconsistent placement namespace")
        words=[t.text for t in stream]
        for helper in ("DoodadMove50","DoodadPosition50"):
            expected=[t.text for t in tokens(galaxy(helper).replace("UMS.DD47.",keys[0][0]))]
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
