"""Player and preload metadata shared by the wizard and CLI."""
from ums_scenario.native import map_core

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
    try:
        return tuple(map_core().human_slots(data))
    except ValueError as exc:
        raise ValueError(f"{exc} Confirm the human slots with --players 1,2.") from exc


def bank_names(map_id):
    """Match ums_bankFile byte for byte. SC2 preloads require literal names."""
    names = map_core().bank_names(map_id)
    if names is None:
        raise ValueError("Choose a literal map ID of 1\u201348 letters, digits or underscores.")
    return tuple(names)
