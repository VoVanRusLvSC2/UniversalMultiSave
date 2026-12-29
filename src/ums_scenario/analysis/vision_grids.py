"""Join closed named-region factories to sparse field codecs and readback."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def named_grids(source, scripts):
    return dict(_analysis().named_vision(source, list(getattr(scripts, "region_names", ()))))


def describe(entries, report, recipes=None):
    report.extend(core.vision_describe(entries, recipes or {}))
