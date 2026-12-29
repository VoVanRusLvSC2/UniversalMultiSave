"""Typed UI handles for one Recovery tree after applying its escape policy."""
from ..native import core


def handle_dimensions(tree, candidates):
    return core.widget_dimensions(tree, candidates, False)[0]


def record_handles(leaves):
    return [path for path, dims in leaves if "." in path and not dims and "[" not in path]


def map_records(tree, candidates):
    # The map only needs scalar names. Avoid evaluating unrelated array bounds.
    return list(core.widget_dimensions(tree, candidates, True)[0])
