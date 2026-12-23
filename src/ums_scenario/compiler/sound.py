"""Recognize an adjacent, single-source SoundPlay and end-offset SoundWait."""

import re

from ..source import clean

# A dynamic lookup or another intervening call could make SoundLastPlayed unstable.
PAIR = re.compile(
    r"(?m)^((?:UMSX_)?SoundPlay\((\w+(?:\[\w+\])?),\s*\w+,\s*\w+,\s*0(?:\.0+)?\);)\n"
    r"SoundWait\(SoundLastPlayed\(\),\s*(\d+(?:\.\d+)?),\s*c_soundOffsetEnd\);$"
)


# Only replay a literal link. Evaluating a computed link twice could repeat side effects.
LITERAL_LINK = r'SoundLink\("[^"\\\n]+",\s*-?\d+\)'
PLAYER_PAIR = re.compile(
    rf"(?m)^((?:UMSX_)?SoundPlayForPlayer\(({LITERAL_LINK}),\s*\w+,\s*"
    r"(?:PlayerGroupAll\(\)|PlayerGroupSingle\(\w+\)|\w+),\s*\d+(?:\.\d+)?,\s*0(?:\.0+)?\);)\n"
    r"SoundWait\(SoundLastPlayed\(\),\s*(\d+(?:\.\d+)?),\s*c_soundOffsetEnd\);$"
)


# Saving the returned handle in a plain variable does not change SoundLastPlayed.
DIRECT_PAIR = re.compile(
    rf"(?m)^((?:UMSX_)?SoundPlay\(({LITERAL_LINK}),\s*(?:PlayerGroupAll\(\)|PlayerGroupSingle\(\w+\)|\w+),\s*"
    r"\d+(?:\.\d+)?,\s*(?P<start>\d+(?:\.\d+)?)\);"
    r"(?:\n\w+\s*=\s*SoundLastPlayed\(\);)?)\n"
    r"SoundWait\(SoundLastPlayed\(\),\s*(\d+(?:\.\d+)?),\s*c_soundOffsetEnd\);$"
)


def sound_waits(actions):
    """Use native playback on first entry and the remaining real deadline on resume."""
    if "SoundWait" not in actions:
        return actions
    masked = clean(actions)
    hits = list(PAIR.finditer(masked))
    for pattern in (PLAYER_PAIR, DIRECT_PAIR):
        hits.extend(m for m in pattern.finditer(actions) if masked[m.start()] != " ")
    for hit in sorted(hits, key=lambda match: match.start(), reverse=True):
        play, link = hit.group(1, 2)
        offset = hit.groups()[-1]
        if hit.groupdict().get("start") is not None:
            offset += "," + hit.group("start")
        text = (
            f"SoundLengthQuery({link});\nSoundLengthQueryWait();\n"
            f"{play}\nUMSW_Audio({link},{offset});"
        )
        actions = actions[: hit.start()] + text + actions[hit.end() :]
    return actions


def sound_references(actions, declarations, flags):
    """Prove stop-only consumption and preserve playback identity across waits."""
    import json
    from ..frontend.recovery_ast import _parser_input, _worker_parser
    if "SoundLastPlayed" not in actions or "sound" not in declarations:
        return actions,set()
    vm,_=_worker_parser()
    parsed=vm.get("umsSoundRefs")(_parser_input("bool Test(){\n"+actions+"\n}"))
    if not parsed:
        return actions,set()
    producers,stops,tests,writes=json.loads(parsed)
    locals_=set(re.findall(r"(?m)^\s*sound\s+(\w+)\s*;",clean(declarations)))
    allowed={v for v,_,_ in producers if v in locals_}
    # A stopped/expired voice can lose its engine handle. Preserve the authored
    # null check separately so it cannot replay a one-shot after resumption.
    guarded=allowed.intersection(row[0] for row in tests)
    if guarded:
        from bisect import bisect_left
        extra=[]
        for i,c in enumerate(_parser_input(actions)):
            if ord(c)>65535:
                extra.append(i+len(extra)+1)
        def offset(i):
            pos=i-len("bool Test(){\n")
            return pos-bisect_left(extra,pos)
        names={v:"uwSoundSet47_"+v for v in sorted(guarded)}
        if any(name in actions+declarations for name in names.values()):
            raise ValueError("ambiguous sound presence variable")
        flags.extend(names.values())
        edits=[(offset(a),offset(b),("!" if eq else "")+names[v])
               for v,a,b,eq in tests if v in guarded]
        for v,end in writes:
            if v in guarded:
                pos=offset(end)
                if actions[pos-1]!=";":
                    raise ValueError("invalid playback assignment boundary")
                edits.append((pos,pos," "+names[v]+"=("+v+"!=null);"))
        for a,b,fragment in sorted(edits,reverse=True):
            if "\n" in actions[a:b]:
                raise ValueError("multiline sound comparison")
            actions=actions[:a]+fragment+actions[b:]
    lines=actions.splitlines()
    for var,line,name in producers:
        if var in allowed and not name.startswith("UMSX_"):
            if not lines[line-1].startswith(name+"("):
                raise ValueError("ambiguous sound producer")
            lines[line-1]="UMSX_"+lines[line-1]
    for var,line in stops:
        if var in allowed:
            if not lines[line-1].startswith("SoundStop("):
                raise ValueError("ambiguous sound consumer")
            lines[line-1]="UMSW_StopSound"+lines[line-1][len("SoundStop"):]
    return "\n".join(lines),allowed
