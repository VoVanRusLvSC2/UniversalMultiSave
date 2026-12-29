"""Bind editor action nodes to the exact cinematic statements selected by Rust."""
from .editor_transaction import apply, snapshot

from .native import core

CINEMA = core.film_module(False)
instrument = core.film_instrument


def film_source(campaign):
    return core.film_module(True) if campaign else CINEMA


def prepare_films(root, code, map_id, includes, expanded):
    """Apply the paired campaign and map-level custom script edits together."""
    output, count, active, changes = core.film_document(snapshot(root), code, map_id, list(includes), expanded)
    apply(root, changes)
    return output, count, active


def local_films(root, code):
    output, count, _ = prepare_films(root, code, None, (), False)
    return output, count


def dialog_waits(actions):
    return core.film_waits(actions, True)
