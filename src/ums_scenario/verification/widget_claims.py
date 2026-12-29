"""Verify original writers separately from reconstruction callbacks."""
from ..native import core


def verify_observed_claims(sources, rows):
    return core.verify_observed_claims(list(sources), rows)


verify_guarded_transfers = core.verify_guarded_transfers
