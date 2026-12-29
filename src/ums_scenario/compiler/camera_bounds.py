"""Capture dynamic bounds once at executable Recovery AST call sites."""
from ..frontend.recovery_ast import call_sites, index
from ..native import core


def _bounds(source):
    tree = index(source)
    if tree["errors"] or any(fn[2] == "CameraSetBounds" for fn in tree["functions"]):
        return None
    sites = call_sites(source, {"CameraSetBounds"})
    return None if sites is None else list(map(tuple, sites))


def observe(code, runtime, files):
    units = [code, runtime, *files.values()]
    if not any("CameraSetBounds" in source for source in units):
        return code, runtime, 0
    plan = core.camera_bounds(units, _bounds)
    if not plan:
        return code, runtime, 0
    output, count = plan
    files.update(zip(tuple(files), output[2:]))
    return output[0], output[1], count
