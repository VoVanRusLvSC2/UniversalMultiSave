"""Bind a once-only block to the same dispatch and region keys as wait frames."""
from ..frontend.recovery_ast import _query, _parser_input, permanent_triggers
from ..native import core
import json


def discover_batches(state, sources, candidates):
    if not candidates:
        return

    def recipes(text):
        return json.loads(_query("umsRegionBatches", _parser_input(text), True))

    def definitions(text):
        raw = _query("umsDefinedFunctions", _parser_input(text))
        return json.loads(raw) if raw is not None else None

    batches, regions = core.discover_batches(
        state, sources, set(candidates), recipes, definitions,
        lambda text: permanent_triggers(text, replacement_owners=True),
    )
    state.region_batches.extend(batches)
    state.startup_regions += tuple(regions)


def render(idx, plan, keys, *, observed=False):
    return core.region_replay(int(idx), plan, keys, observed=observed)
