"""Adapt typed native UI evidence to the report's Python candidate slots."""
from functools import partial

from ..compiler.ui_candidates import Candidate, Origin
from ..native import core


def describe_layouts(report, routes):
    core.ui_layouts(report, {path: len(bindings) for path, bindings in routes})


def describe_widgets(report, *, shared_recipes, **facts):
    core.ui_widgets(report, shared_recipes, facts, partial(Candidate, Origin.REBUILD_CHILD))


def describe_live_controls(report, owners, kinds, displaced):
    core.ui_live(report, owners, kinds, displaced, partial(Candidate, Origin.LIVE_CHILD))


def describe_player_images(report, pairs, effects):
    core.ui_player_images(report, [(panel, image, list(effects[panel]))
                                   for panel, (image, _) in pairs.items()])
