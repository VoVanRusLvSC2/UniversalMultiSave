"""Lower proven anonymous image panels to per-invocation UI identities."""

import json

from ..frontend.recovery_ast import _worker_parser
from ..native import core


def lower_overlay(actions, declarations, owner, code, initial=""):
    from ..frontend.recovery_ast import _analysis
    from .pending_ui import scope
    text, decl, raw = scope(code).wait_overlay(_analysis(), actions, declarations, owner, initial)
    return text, decl, json.loads(raw)[1] if raw else None


def emit_overlays(plans):
    return core.emit_overlays({owner: json.dumps(recipe) for owner, (recipe, _) in plans.items()})


def active_overlays(workers, overlays, report):
    """Discard plans from abandoned compilation attempts."""
    overlays = {i: plan for i, plan in overlays.items()
                if i in workers and "UMSW48_NewOverlay(" in workers[i][1]}
    for i, (_, worker, *_) in workers.items():
        if i in overlays or "CreateDialogItemImage" not in worker or "DialogLastCreated" not in worker:
            continue
        vm, _ = _worker_parser()
        if vm.get("umsOverlayReview")(worker):
            report.append(f"OverlayReview48\t{i}\tImplicit image parent after a wait in source order")
    for i, (_, slot) in overlays.items():
        report.append(f"Overlay48\t{i}\t{slot}")
    return overlays
