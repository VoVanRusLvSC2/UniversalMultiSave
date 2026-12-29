"""Expose the frame compiler's unit register analysis to source probes."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def pin_unit(actions, declarations, code):
    from ..frontend.recovery_ast import index
    shadow = {fn for _, _, fn in index(code)["functions"]} if "UnitLastCreated" in code else set()
    return core.pin_unit(_analysis(), actions, declarations, code, shadow)
