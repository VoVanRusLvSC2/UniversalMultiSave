"""Exclude only the exact, verified interleaved replay block."""
from ..native import core


def verify_runs(words, ends, rows, built):
    # Reconstruct the manifest from the final report and check token bounds
    # independently of any offsets or builder tables supplied by the caller.
    return core.verify_branch_order(words, rows)
