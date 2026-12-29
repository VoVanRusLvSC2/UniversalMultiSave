"""Bind a once-only block to the same dispatch and region keys as wait frames."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def discover_batches(state, sources, candidates, paths, report_index):
    if not candidates:
        return

    batches, regions, records = core.discover_batches(state, sources, set(candidates), _analysis())
    # Keep source-order diagnostics even for blocks with no ownership proof.
    state.warnings[report_index:report_index] = [
        f"RegionBatch49\t{paths[i]}:{line}\t{owner}\t{recipe}"
        for i, line, owner, recipe in records
    ]
    state.region_batches.extend(batches)
    state.startup_regions += tuple(regions)


def render(idx, plan, keys, *, observed=False):
    return core.region_replay(int(idx), plan, keys, observed=observed)
