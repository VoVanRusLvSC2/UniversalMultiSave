"""Recognize an adjacent, single-source SoundPlay and end-offset SoundWait."""

import re

from ..source import clean

# A dynamic lookup or another intervening call could make SoundLastPlayed unstable.
PAIR = re.compile(
    r"(?m)^(SoundPlay\((\w+(?:\[\w+\])?),\s*\w+,\s*\w+,\s*0(?:\.0+)?\);)\n"
    r"SoundWait\(SoundLastPlayed\(\),\s*(\d+(?:\.\d+)?),\s*c_soundOffsetEnd\);$"
)


def sound_waits(actions):
    """Use native playback on first entry and the remaining real deadline on resume."""
    if "SoundWait" not in actions:
        return actions
    for hit in reversed(list(PAIR.finditer(clean(actions)))):
        play, link, offset = hit.groups()
        text = (
            f"SoundLengthQuery({link});\nSoundLengthQueryWait();\n"
            f"{play}\nUMSW_Audio({link},{offset});"
        )
        actions = actions[: hit.start()] + text + actions[hit.end() :]
    return actions
