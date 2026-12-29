"""Run Recovery against the authored script and its lowered workers."""
from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import _parser_input, _standalone
from ..native import core


def _query():
    return RecoveryQueries(_standalone("vision_id"), False).get("umsVisionIds")


def verified_whole(program, rows, lowered):
    """Match field operations across worker extraction and unrelated helper clones."""
    if "VisRevealerLastCreated" not in program:
        return {}

    def traces(keys, lifted):
        source = "\n".join(lowered) if lifted else program
        return _query()(_parser_input(source), keys, False, True, lifted)

    return core.vision_sources(rows, (), traces, True)


def placed_ids(source, rows, ids, motion=()):
    if "VisRevealerLastCreated" not in source or not (
            "RegionEntireMap" in source or ids and "RegionFromId" in source):
        return {}

    def sites(keys, _lifted):
        return _query()(_parser_input(source), keys, bool(ids) and set(ids) <= set(motion))

    return core.vision_sources(rows, ids, sites, False)


def verified_sources(program, rows, ids, lowered, motion=()):
    """Match all cursor and lifecycle operations across lifted function bodies."""
    from collections import Counter
    from ..frontend.recovery_ast import call_sites
    placed = placed_ids(program, rows, ids, motion)
    if not placed:
        return {}
    routes = {"VisRevealerCreate", "VisRevealerLastCreated", "VisRevealerDestroy", "VisRevealerEnable"}
    before = call_sites(program, routes)
    after = [call_sites(part, routes) for part in lowered]
    if before is None or None in after:
        return {}
    counts = Counter(name for part in after for _, _, name in part)
    return placed if counts == Counter(name for _, _, name in before) else {}
