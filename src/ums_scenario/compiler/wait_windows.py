"""Inspect the native local-window plan without assembling the full runtime."""
from ..frontend.recovery_ast import _analysis
from ..native import core
from .frames import _rows


def plan_windows(workers, report, factories=None):
    scripts, windows, recipes, notes = core.frame_windows(
        _analysis(), _rows(workers), factories is not None
    )
    if factories is not None:
        factories.update(recipes)
    if report is not None:
        report.extend(notes)
    result = {}
    for owner, script in scripts:
        name, _, count, widths = workers[owner]
        result[owner] = (name, script, count, widths)
    return result, windows
