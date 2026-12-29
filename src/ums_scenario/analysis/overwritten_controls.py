"""Keep temporary handles in the game copy, preserving original GUI sources."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def retain_controls(files, main):
    return core.retain_controls(files, main, _analysis())
