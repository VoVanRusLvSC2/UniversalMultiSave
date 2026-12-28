"""Reject packed continuations that use LastCreated on the resumed branch."""


from ..compiler.screen_wait import DISPLAY, SlotTemplate
from ..templates import galaxy
from ..parser.lexer import tokens


def _check_slot(words, ends, start, stop, record, flags):
    _, owner, slot, callback = record
    if not slot.isdecimal() or not 1<=int(slot)<=50 or len(flags)!=5:
        raise ValueError("Invalid screen slot "+owner)
    calls = [i for i in range(start,stop) if words[i]==DISPLAY]
    if len(calls)!=2:
        raise ValueError("Missing screen constructor "+callback)
    create = []
    for pos in calls:
        end = ends[pos+1]
        if words[pos+2]!=slot or words[end-1]!=callback or words[end+1]!=";":
            raise ValueError("Wrong screen callback "+callback)
        end+=2
        if words[end]=="libNtve_gf_SetScreenButtonBorderImage":
            end=ends[end+1]+2
        create.append(words[pos:end])
    if create[0]!=create[1]:
        raise ValueError("Changed screen recipe "+callback)
    expected = SlotTemplate(galaxy("ScreenSlot50")).substitute(
        slot=slot,callback=callback,create=" ".join(create[0]))
    body=[t.text for t in tokens(expected)]
    sites=[i for i in range(1,len(words)) if words[i]=="uwScreenPublished50" and words[i-1]=="bool"]
    if len(sites)!=1 or words[sites[0]-1:sites[0]-1+len(body)]!=body:
        raise ValueError("Changed screen checkpoint "+callback)
    capture="".join(words[calls[0]+len(create[0]):flags[3]])
    if capture != f"uwScreenPublished50=libNtve_gf_ScreenButton({slot})!=c_invalidDialogControlId;uwScreenResume=uwEpoch>0;}}if(uwPc==0||false){{if(false||(uwPc==0&&(":
        raise ValueError("Missing screen publication "+callback)
    early = words[flags[3]:flags[4]]
    if ("uwScreenPublished50" not in early or
            [early[i+2:i+5] for i,w in enumerate(early) if w in ("UMSX_Fade","DialogControlFadeTransparency")]!=
            [["libNtve_gf_ScreenButton","(",slot], ["DialogControlLastCreated","(",")"]]):
        raise ValueError("Invalid early screen fade "+callback)
    for hook,name in zip(galaxy("ScreenHooks50").splitlines(),("UMSW_Validate","UMSW_Save","UMSW_Load"),strict=True):
        defs = [i for i,v in enumerate(words) if v==name and words[i-1]=="bool"]
        if len(defs)!=1:
            raise ValueError("Missing screen hook "+name)
        block = ends[defs[0]+1]+1
        if "".join(words[block:ends[block]]).count("".join(t.text for t in tokens(hook)))!=1:
            raise ValueError("Changed screen hook "+name)


def _check_binding(words, rows, callback):
    """The recipe alone cannot prove that the callback survived packaging."""
    created = [words[i+4] for i, word in enumerate(words) if word == callback
               and words[i+1:i+4] == ["=", "TriggerCreate", "("] and words[i+5:i+6] == [")"]]
    if len(created) != 1 or not created[0].startswith('"'):
        raise ValueError("Missing screen callback constructor " + callback)
    guard = ["TriggerGetFunction", "(", callback, ")", "!=", created[0]]
    register = ["UMS_RegisterTrigger", "(", "k", ",", callback, ")"]
    for pattern, count in ((guard, 2), (register, 1)):
        if sum(words[i:i+6] == pattern for i,w in enumerate(words) if w == pattern[0]) != count:
            raise ValueError("Invalid screen callback binding " + callback)
    if sum(row.split("\t", 3)[:3] == ["Supported", "trigger", callback] for row in rows) != 1:
        raise ValueError("Missing screen callback evidence " + callback)


def verify(stream, ends, rows, *, packed=False):
    owners = [row.split("\t")[1] for row in rows if row.startswith("ScreenContinuation50\t")]
    records = [row.split("\t") for row in rows if row.startswith("ScreenSlot50\t")]
    if len(records)>1 or (records and records[0][1] not in owners):
        raise ValueError("Orphan screen slot")
    if packed and not records and any(t.text == "UMSW_Screen50" for t in stream):
        raise ValueError("Missing screen slot evidence")
    if not owners:
        return
    words = [t.text for t in stream]
    for owner in owners:
        name = "UMSW_Run"+owner
        bodies = [i+4 for i,w in enumerate(words) if w==name and words[i+1:i+5]==["(",")","{","int"]]
        if len(bodies)!=1:
            raise ValueError(f"Missing screen worker {name}")
        start = bodies[0]
        stop = ends[start-1]
        flags = [i for i in range(start,stop) if words[i]=="uwScreenResume"]
        bound = bool(records and records[0][1]==owner)
        if bound:
            if packed:
                _check_binding(words, rows, records[0][3])
            _check_slot(words, ends, start, stop, records[0], flags)
        if len(flags)!=(5 if bound else 4) or [words[i+1:i+3] for i in flags[:3]]!=[["=","false"],["=","true"],["=","uwEpoch" if bound else "false"]]:
            raise ValueError(f"Damaged screen resume path {name}")
        branch = next((i for i in range(flags[-1],stop) if words[i]=="{"),None)
        if branch is None or ends[branch]>=stop:
            raise ValueError(f"Missing screen resume branch {name}")
        end = ends[branch]
        path = words[branch:end]
        slots = [path[i+2] for i,w in enumerate(path) if w in (
            "libNtve_gf_ScreenButton","libNtve_gf_DisplayScreenButton","libNtve_gf_SetScreenButtonBorderImage")]
        fades = [path[i+2] for i,w in enumerate(path) if w in ("UMSX_Fade","DialogControlFadeTransparency")]
        if (len(set(slots))!=1 or not slots[0].isdecimal() or path.count("libNtve_gf_DisplayScreenButton")!=1
                or fades!=["libNtve_gf_ScreenButton"]*2 or "DialogControlLastCreated" in path or
                words[end+1:end+3]!=["else","{"] or "DialogControlLastCreated" not in words[end+3:ends[end+2]]):
            raise ValueError(f"Wrong delayed screen button {name}")
