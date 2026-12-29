"""Match library-scoped GUI lifetime facts with the exported Recovery AST."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def guard_retained(source, kind, expected, local_expected=0, cutscenes=0, libraries=()):
    counts = expected, local_expected, cutscenes
    return core.retain_handles(source, kind, counts, list(libraries), _analysis())
