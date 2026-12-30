"""Pass Recovery call sites and the map's own GameData root to the native resolver."""
from ..frontend.recovery_ast import _analysis
from ..native import core

CODECS = dict(core.USER_CODECS)
routine = core.user_routine
calls = core.user_calls


def selectors(source, folder=None):
    return _analysis().user_fields(source, folder)
