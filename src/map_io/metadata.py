"""Player and preload metadata shared by the wizard and CLI."""
import re
from ums_scenario.native import core

PLAYER_SLOTS = range(1, 16)


def player_slots(source, override=None):
    """Read the User rows from the v32, v34 or v39 MapInfo stream, leaving the map untouched."""
    if override is not None:
        slots = tuple(sorted(set(override)))
        if not slots or any(n not in PLAYER_SLOTS for n in slots):
            raise ValueError("Specify human slots from 1 to 15.")
        return slots

    path = source / "MapInfo"
    if not path.is_file():
        raise ValueError("Missing MapInfo. Specify human slots with --players 1,2.")
    data = path.read_bytes()
    if core is not None:
        try:
            return tuple(core.human_slots(data))
        except ValueError as exc:
            raise ValueError(f"{exc} Confirm the human slots with --players 1,2.") from exc
    return _reference_slots(data)


def _reference_slots(data):
    pos = 24

    def take(n):
        nonlocal pos
        start = pos
        pos += n
        if pos > len(data):
            raise ValueError("Truncated MapInfo.")
        return data[start:pos]

    def u32():
        return int.from_bytes(take(4), "little")

    def string():
        take(data.index(0, pos) - pos + 1)

    def short():
        take(int.from_bytes(take(2), "little"))

    try:
        version = int.from_bytes(data[4:8], "little")
        if data[:4] != b"IpaM" or version not in (32,34,39):
            raise ValueError("Unsupported MapInfo version.")
        for _ in range(2):
            mode = u32()
            if mode > 2:
                raise ValueError("Invalid MapInfo mode.")
            if mode == 2:
                string()
        string()
        if version==39:
            string()
        take(8)
        string()
        string()
        take(24)
        string()
        short()
        take(24)
        if version in (32,34):
            take(29)
        else:
            string()
            short()
            short()
            take(4 + 20 + 1)
            authors = u32()
            if authors > 999:
                raise ValueError("Invalid author count.")
            for _ in range(authors):
                string()
                take(12)
            short()
        count = u32()
        if not 1 <= count <= 16:
            raise ValueError("Invalid player count.")
        seats = {}
        for _ in range(count):
            seat = take(1)[0]
            role = u32()
            if role > 4 or seat > 16 or seat in seats:
                raise ValueError("Invalid player table.")
            seats[seat] = role
            take(4)
            string()
            take(12)
            string()
        return player_slots(None, [n for n, role in seats.items() if role == 1])
    except ValueError as exc:
        raise ValueError(f"{exc} Confirm the human slots with --players 1,2.") from exc


def bank_names(map_id):
    """Match ums_bankFile byte for byte. SC2 preloads require literal names."""
    if core is not None:
        names = core.bank_names(map_id)
        if names is not None:
            return tuple(names)
        raise ValueError("Choose a literal map ID of 1\u201348 letters, digits or underscores.")
    if not re.fullmatch(r"[A-Za-z0-9_]{1,48}", map_id):
        raise ValueError(
            "Choose a literal map ID of 1–48 letters, digits or underscores."
        )
    base = "UMS12" + map_id.replace("0", "00").replace("_", "0X")
    return tuple(base + side + part for part in ("", *map(str, range(1, 32))) for side in "AB")
