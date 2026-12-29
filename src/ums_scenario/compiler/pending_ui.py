"""Adapt cached Recovery facts and saved slots to the native continuation tree."""
from functools import lru_cache
from typing import NamedTuple

from ..native import core


@lru_cache(maxsize=2)
def scope(code):
    return core.FrameSource(code)


class StageCase(NamedTuple):
    step: int
    child: bool
    constructor: str
    guards: list
    indices: tuple


def index_checks(plans, workers):
    return core.index_checks(plans, set(workers))


def emit_staging(plans, workers):
    return core.emit_staging(plans, {owner: w[1] for owner, w in workers.items()})
