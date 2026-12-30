"""Capture dynamic bounds once at executable Recovery AST call sites."""
from ..frontend.recovery_ast import _analysis


def observe(code, runtime, files):
    units = [code, runtime, *files.values()]
    if not any("CameraSetBounds" in source for source in units):
        return code, runtime, 0
    plan = _analysis().camera_bounds(units)
    if not plan:
        return code, runtime, 0
    output, count = plan
    files.update(zip(tuple(files), output[2:]))
    return output[0], output[1], count
