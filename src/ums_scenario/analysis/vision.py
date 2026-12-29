"""Match compact per-player vision factories and check presentation owners."""

from ..frontend.recovery_ast import _parser_input
from ..native import core
from ..frontend.storage import storage


def regions(source, *, require_complete=False):
    """Use the same Recovery reference walk as the sparse revealer registry."""
    if "VisRevealerCreate" not in source:
        return {}
    from .vision_release import _query

    def factories(keys):
        return _query()(_parser_input(source), keys, False, False, False, True)

    # A user script can declare globals without the editor naming convention.
    # A mixed static/dynamic family must use the shared registry as a whole.
    rows = storage(source, all_globals=True) or ()
    recipes = core.vision_fixed(rows, factories)
    if require_complete and any(kind == "revealer" and path not in recipes for path, kind, _ in rows):
        return {}
    return recipes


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
