"""Recognize an adjacent, single-source SoundPlay and end-offset SoundWait."""

import re

from ..source import clean

# A dynamic lookup or another intervening call could make SoundLastPlayed unstable.
PAIR = re.compile(
    r"(?m)^(SoundPlay\((\w+(?:\[\w+\])?),\s*\w+,\s*\w+,\s*0(?:\.0+)?\);)\n"
    r"SoundWait\(SoundLastPlayed\(\),\s*(\d+(?:\.\d+)?),\s*c_soundOffsetEnd\);$"
)


# Only replay a literal link. Evaluating a computed link twice could repeat side effects.
LITERAL_LINK = r'SoundLink\("[^"\\\n]+",\s*-?\d+\)'
PLAYER_PAIR = re.compile(
    rf"(?m)^((?:UMSX_)?SoundPlayForPlayer\(({LITERAL_LINK}),\s*\w+,\s*"
    r"(?:PlayerGroupAll\(\)|\w+),\s*\d+(?:\.\d+)?,\s*0(?:\.0+)?\);)\n"
    r"SoundWait\(SoundLastPlayed\(\),\s*(\d+(?:\.\d+)?),\s*c_soundOffsetEnd\);$"
)


# Saving the returned handle in a plain variable does not change SoundLastPlayed.
DIRECT_PAIR = re.compile(
    rf"(?m)^(SoundPlay\(({LITERAL_LINK}),\s*(?:PlayerGroupAll\(\)|\w+),\s*"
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
