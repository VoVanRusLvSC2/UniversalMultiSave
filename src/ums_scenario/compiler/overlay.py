"""Lower proven anonymous image panels to per-invocation UI identities."""

import json

from ..native import core


def lower_overlay(actions, declarations, owner, code, initial=""):
    from ..frontend.recovery_ast import _analysis
    from .pending_ui import scope
    text, decl, raw = scope(code).wait_overlay(_analysis(), actions, declarations, owner, initial)
    return text, decl, json.loads(raw)[1] if raw else None


def emit_overlays(plans):
    return core.emit_overlays({owner: json.dumps(recipe) for owner, (recipe, _) in plans.items()})


def prepare_ui(workers, overlays, screens, report):
    """Only transfer possible UI owners across the host boundary."""
    from ..frontend.recovery_ast import _analysis

    bodies = [(owner, worker[1]) for owner, worker in workers.items()
              if owner in overlays or owner in screens or "CreateDialogItemImage" in worker[1]]
    if not bodies:
        return {}, None
    slots = [(owner, slot) for owner, (_, slot) in overlays.items()]
    active, screen, notes = core.frame_ui(_analysis(), bodies, slots, screens)
    report.extend(notes)
    return {owner: overlays[owner] for owner in active}, screen
