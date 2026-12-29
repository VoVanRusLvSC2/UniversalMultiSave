"""Lower replayable engine barriers and resolve constant local dimensions."""

from ..native import core
from ..frontend.recovery_ast import _analysis, index


def idle_calls(actions, body):
    return _analysis().idle_calls(actions, body)


def constant_extents(declarations, source):
    if "[" not in declarations:
        return declarations
    constants = {}
    if source and "const" in source:
        tree = index(source)
        if not tree["errors"]:
            constants = {n: int(v) for n, v in tree["intConstants"] if v.isdecimal() and len(v) <= 18}
    return core.worker_extents(declarations, constants)


def bank_aliases(actions, declarations, source):
    return _analysis().bank_aliases(actions, declarations, source)
