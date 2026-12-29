"""Expose the native sequence checks to the independent archive verifier."""
from ..native import core

fixed_key = core.fixed_sequence_key


def stage_fades(workers, io):
    return core.frame_fades([(int(i), row[1]) for i, row in workers.items()], io)
