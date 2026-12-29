"""Join closed named-region factories to sparse field codecs and readback."""
import json
from ..frontend.query_cache import RecoveryQueries
from ..frontend.recovery_ast import _parser_input, _standalone
from ..native import core


def named_grids(source, scripts):
    labels = getattr(scripts, "region_names", ())
    if not labels or "VisRevealerCreate" not in source or "RegionFromName" not in source:
        return {}
    bundle = _standalone("vision_grid")
    query = RecoveryQueries(bundle, False).get("umsVisionGrid")
    return dict(json.loads(query(_parser_input(source), json.dumps(labels))))


def describe(entries, report, recipes=None):
    report.extend(core.vision_describe(entries, recipes or {}))
