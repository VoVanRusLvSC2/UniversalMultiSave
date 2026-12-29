"""Adapter for the native ordered region contract and component audit."""
from ..native import core


def verify_batches(stream, ends, rows, *, packed=False):
    return core.verify_region_replay([t.text for t in stream], list(rows), packed)


def expand_region_claims(rows, claims):
    return core.expand_region_claims(list(rows), list(claims))


def verify_observers(sources, rows):
    return core.verify_region_observers(list(sources), list(rows))
