"""Connect the native placement journal to the remaining host lifecycle."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def _ids(values):
    return [n for n in values if type(n) is int and 0 < n <= 2147483647]


def placement_heights(folder, ids):
    return core.doodad_defaults(folder, _ids(ids))[0] if folder else {}


def placement_tints(folder, ids):
    return core.doodad_defaults(folder, _ids(ids))[1] if folder else {}


def project(code, runtime, identities, lifecycle, folder=None):
    ids = _ids(identities)
    if not ids:
        return code, runtime, ""
    code, runtime, note = core.placed_doodads(_analysis(), code, runtime, ids, folder)
    if note:
        lifecycle.capture.append("UMSD47_IO(true);")
        lifecycle.restore.append("UMSD47_IO(false);")
    return code, runtime, note
