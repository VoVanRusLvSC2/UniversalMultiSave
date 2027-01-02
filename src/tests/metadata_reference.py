"""Legacy decoder for differential tests only."""
from map_io.metadata import player_slots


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
        if data[:4] != b"IpaM" or version not in (32,34,38,39):
            raise ValueError("Unsupported MapInfo version.")
        for _ in range(2):
            mode = u32()
            if mode > 2:
                raise ValueError("Invalid MapInfo mode.")
            if mode == 2:
                string()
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
        elif version == 38:
            extension = take(34)
            if any(extension[:3] + extension[-6:]):
                raise ValueError("Unsupported MapInfo 38 extension.")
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
