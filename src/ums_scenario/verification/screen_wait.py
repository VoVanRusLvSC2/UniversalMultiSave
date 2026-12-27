"""Reject packed continuations that use LastCreated on the resumed branch."""


def verify(stream, ends, rows):
    owners = [row.split("\t")[1] for row in rows if row.startswith("ScreenContinuation50\t")]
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
        if len(flags)!=4 or [words[i+1:i+3] for i in flags[:3]]!=[["=","false"],["=","true"],["=","false"]]:
            raise ValueError(f"Damaged screen resume path {name}")
        branch = next((i for i in range(flags[3],stop) if words[i]=="{"),None)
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
