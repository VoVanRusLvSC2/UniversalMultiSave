"""Lower replayable engine barriers and resolve constant local dimensions."""

from ..native import core
from ..frontend.recovery_ast import _analysis, tree_analysis


def idle_calls(actions, body):
    return _analysis().idle_calls(actions, body)


def constant_extents(declarations, source):
    if "[" not in declarations:
        return declarations
    return core.worker_extents(tree_analysis(), declarations, source)


def bank_aliases(actions, declarations, source):
    return _analysis().bank_aliases(actions, declarations, source)
