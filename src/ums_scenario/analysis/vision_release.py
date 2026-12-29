"""Match Recovery origins against the map and its lowered workers."""
from ..frontend.recovery_ast import _analysis


def verified_whole(program, rows, lowered):
    return _analysis().vision_rules(program, rows, ([], []), True, list(lowered))


def placed_ids(source, rows, ids, motion=()):
    return _analysis().vision_rules(source, rows, (list(ids), list(motion)), False, None)


def verified_sources(program, rows, ids, lowered, motion=()):
    return _analysis().vision_rules(program, rows, (list(ids), list(motion)), False, list(lowered))
