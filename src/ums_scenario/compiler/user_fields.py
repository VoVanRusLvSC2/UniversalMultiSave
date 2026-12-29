"""Pass Recovery call sites and the map's own GameData root to the native resolver."""
from ..frontend.recovery_ast import _parser_input, _query, _signatures
from ..native import core

CODECS = dict(core.USER_CODECS)
routine = core.user_routine
calls = core.user_calls


def selectors(source, folder=None):
    if not any(prefix in source for prefix in ("UserDataSet", "UserDataLoad", "UserDataReset")):
        return [], []
    sdk = _signatures()
    result = _query("umsCatalogTargets", _parser_input(source), core.user_writers(sdk))
    if result is None:
        return [], ["UserDataReview\tAST diagnostics prevent selector resolution"]
    return core.user_selectors_for_map(result, sdk, folder)
