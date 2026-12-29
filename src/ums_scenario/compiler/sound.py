"""Compatibility API for native playback and sound presence analysis."""
from ..frontend.recovery_ast import _analysis
from ..native import core


sound_waits = core.sound_waits


def sound_references(actions, declarations, flags):
    actions, tracked, variables = _analysis().sound_references(actions, declarations)
    flags.extend(variables)
    return actions, tracked
