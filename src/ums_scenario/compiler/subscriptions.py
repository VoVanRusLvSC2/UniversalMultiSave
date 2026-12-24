"""Pair each verified subscription capture with a preflight on the same bank key."""
from ..templates import galaxy


def checkpoint(path, field, callback, key_line, checks, ranges, players, areas):
    for sites, name in ((ranges, "RangePoint"), (players, "PlayerEvent"), (areas, "EventRegion")):
        if path not in sites:
            continue
        def emit(phase):
            return (galaxy(name+phase).replace("@field", field).replace("@callback", callback)
                    .replace("@count", str(len(sites[path]))))
        checks.extend([key_line, emit("Check")])
        return "\n" + emit("Save")
    return ""
