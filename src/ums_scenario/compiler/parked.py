"""Lower replayable engine barriers and resolve constant local dimensions."""

from ..native import core
from ..frontend.recovery_ast import _analysis, index


def idle_calls(actions, body):
    return _analysis().idle_calls(actions, body)


def constant_extents(declarations, source):
    if "[" not in declarations:
        return declarations
    return core.worker_extents(declarations, dimensions(source))


def dimensions(source):
    constants = {}
    if source and "const" in source:
        tree = index(source)
        if not tree["errors"]:
            constants = {n: int(v) for n, v in tree["intConstants"] if v.isdecimal() and len(v) <= 18}
    return constants


def bank_aliases(actions, declarations, source):
    return _analysis().bank_aliases(actions, declarations, source)
