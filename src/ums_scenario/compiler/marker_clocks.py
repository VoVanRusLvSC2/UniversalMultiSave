"""Join finite marker recipes to their unique executable publications."""
from ..frontend.recovery_ast import _analysis
from ..native import core

key = core.marker_key
render = core.marker_template


def observe(original, source, workers, libraries, markers, catalog):
    if not markers or "libNtve_gf_CreatePingFacingAngle" not in original:
        return source, workers
    main, updated, additions = _analysis().marker_clocks(
        original, [source, workers], list(libraries.values()), set(markers), len(catalog)
    )
    for field, number, span, model in additions:
        catalog[field] = (number, span) if model is None else (number, span, model)
    return main, updated
