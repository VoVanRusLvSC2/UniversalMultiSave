"""Join finite marker recipes to their unique executable publications."""
from ..frontend.recovery_ast import call_sites
from ..native import core

key = core.marker_key
render = core.marker_template


def _sites(source):
    if "PingLastCreated" not in source:
        return []
    calls = call_sites(source, {"PingLastCreated"}, exclude_local=True)
    return list(map(tuple, calls or ()))


def observe(original, source, workers, libraries, markers, catalog):
    from ..rewind import persistent_arrays
    if not markers or "libNtve_gf_CreatePingFacingAngle" not in original:
        return source, workers

    spans, models = {}, {}
    persistent_arrays(original, scalar=True, strict="readback", spans=spans, models=models)
    timed = {name: (span, models[name]) for name, span in spans.items() if name in markers}
    if not timed or any("UMSP50_" in unit or "umsp50" in unit
                        for unit in (source, workers, *libraries.values())):
        return source, workers
    main, updated, additions = core.marker_clocks(
        source, workers, list(libraries.values()), [_sites(source), _sites(workers)],
        timed, len(catalog),
    )
    for field, number, span, model in additions:
        catalog[field] = (number, span) if model is None else (number, span, model)
    return main, updated
