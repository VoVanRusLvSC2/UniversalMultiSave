"""Bind every saved global playback reference to its pre-world validation."""
from ..parser.lexer import tokens
from ..presentation import binding_key
from ..templates import sound_records
from .packed_tokens import compact_script, matching_names, phase_bodies


def verify_sound_records(stream, ends, rows):
    entries = [r.split("\t") for r in rows if r.startswith("SoundRecord50\t")]
    name = "UMSF50_SoundRecord"
    tracked = [r.split("\t")[2] for r in rows if r.startswith("Partial\tsound\t")
               and "\tTracked playback and host or position." in r]
    if not entries and not matching_names(stream, name):
        if tracked:
            raise ValueError("Missing playback reference preflight")
        return
    packed = compact_script(stream)
    if (not entries or packed.count(compact_script(tokens(sound_records()))) != 1
            or packed.count(name+"(") != len(entries)+1
            or packed.count('UMSX_Bind(24,TriggerCreate("UMS_AutoCheckFields"));') != 1):
        raise ValueError("Missing or altered playback preflight")
    phases = phase_bodies(stream, ends)
    seen = set()
    for _, kind, path, sizes in entries:
        widths = [] if sizes == "-" else sizes.split(",")
        if (kind != "sound" or path in seen
                or any(not width.isdecimal() or int(width)<1 for width in widths)):
            raise ValueError("Invalid playback binding "+path)
        seen.add(path)
        key = binding_key(path, kind)
        loops = [(f"i{i}", size) for i,size in enumerate(widths)]
        begin = "".join(f"{i}=0;while({i}<{size}){{" for i,size in loops)
        begin += f'k="{key}"'+"".join(f'+"_"+IntToString({i})' for i,_ in loops)+";"
        end = "".join(f"{i}+=1;}}" for i,_ in reversed(loops))
        actions = {
            "UMS_AutoSave": f"UMS_SaveInt(k,UMSX_SoundSlot({path}));",
            "UMS_AutoRestore": f"{path}=UMSX_ReplayedSound(UMS_LoadInt(k));",
            "UMS_AutoCheckFields": 'if(!UMSF50_SoundRecord(k)){DataTableSetString(true,"UMS.Block","Invalid sound record "+k);returnfalse;}',
        }
        for phase, stmt in actions.items():
            if phases.get(phase, "").count(begin+stmt+end) != 1:
                raise ValueError("Wrong playback binding in "+phase+" for "+path)
    if sorted(seen) != sorted(tracked):
        raise ValueError("Inconsistent playback inventory")
