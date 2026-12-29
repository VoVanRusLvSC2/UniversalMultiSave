"""Adapt cached Recovery facts and saved slots to the native continuation tree."""
from functools import lru_cache
from typing import NamedTuple

from ..frontend.recovery_ast import _constant_events, index
from ..native import core


@lru_cache(maxsize=1)
def scope(code):
    return core.PendingScope(index(code), _constant_events())


class StageCase(NamedTuple):
    step: int
    child: bool
    constructor: str
    guards: list
    indices: tuple


def stage_handoffs(tree, ast, fields, body):
    return [StageCase(step, child, ctor, guards, tuple(indices))
            for step, child, ctor, guards, indices in tree.staged(ast, dict(fields), body)]


def index_checks(plans, workers):
    return core.index_checks(plans, set(workers))


def emit_staging(plans, workers):
    return core.emit_staging(plans, {owner: w[1] for owner, w in workers.items()})
