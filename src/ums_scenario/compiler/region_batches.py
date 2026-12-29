"""Bind a once-only block to the same dispatch and region keys as wait frames."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def discover_batches(state, sources, candidates):
    if not candidates:
        return

    batches, regions = core.discover_batches(state, sources, set(candidates), _analysis())
    state.region_batches.extend(batches)
    state.startup_regions += tuple(regions)


def render(idx, plan, keys, *, observed=False):
    return core.region_replay(int(idx), plan, keys, observed=observed)
