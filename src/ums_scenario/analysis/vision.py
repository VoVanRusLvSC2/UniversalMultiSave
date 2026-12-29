"""Match compact per-player vision factories and check presentation owners."""

from ..frontend.recovery_ast import _analysis
from ..native import core
from ..frontend.storage import storage


def regions(source, *, require_complete=False):
    """Use the same Recovery reference walk as the sparse revealer registry."""
    if "VisRevealerCreate" not in source:
        return {}
    rows = storage(source, all_globals=True) or ()
    return _analysis().fixed_vision(source, rows, require_complete)


def emit(recipes, transformed, lifecycle):
    source, owners = core.fixed_vision_workers(recipes, transformed)
    if owners:
        lifecycle.capture.append("UMSR_SaveVision();")
        lifecycle.restore.append("UMSR_LoadVision();")
    return source, owners


def presentation_owners(original, transformed, repaint, markers, marker_source="", excluded=(), *, clocks=None, workers="", verified=None):
    """Credit a handle family only if all actual slots have matching lifetime hooks."""
    if verified is not None:
        verified.clear()
    result, proved = core.presentation_owners(
        original, transformed, repaint, set(markers), set(excluded),
        clocks or {}, (marker_source, workers),
    )
    if verified is not None:
        verified.update(proved)
    return result
