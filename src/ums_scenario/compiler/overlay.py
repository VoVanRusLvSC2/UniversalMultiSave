"""Lower proven anonymous image panels to per-invocation UI identities."""

import hashlib
import json
import re

from ..frontend.recovery_ast import _worker_parser
from ..templates import galaxy


def lower_overlay(actions, declarations, owner, code, initial=""):
    if not all(token in actions for token in ("DialogLastCreated", "CreateDialogItemImage", "Wait(")):
        return actions, declarations, None
    if not all(sig in code for sig in ("int UMSL47_RegisterDialog(", "bool UMSL47_ImageLive(",
                                       "void UMSL47_DialogDestroy(")):
        return actions, declarations, None
    if "uwOverlay48" in actions or "UMSW48_NewOverlay" in actions:
        return actions, declarations, None
    vm, _ = _worker_parser()
    plan = vm.get("umsWaitOverlay")("bool Test(){\n"+declarations+"\n", actions, initial)
    if not plan:
        return actions, declarations, None
    edited, recipe = json.loads(plan)
    edited = edited.replace("UMSW48_NewOverlay(@owner)", f"UMSW48_NewOverlay({owner})", 1)
    return edited, declarations+"\n    int uwOverlay48;\n", recipe


def emit_overlays(plans):
    """Expand each owner once. Artwork strings must never be template input."""
    values = {"dialogs": [], "images": [], "limits": []}
    for owner, (recipe, _) in sorted(plans.items()):
        args = dict(recipe, owner=str(owner), dialog=", ".join(recipe["dialog"]),
                    image=", ".join(recipe["image"]), size=str(recipe["size"]))
        for key, fragment in zip(values, galaxy("WaitOverlayFactory48").split("// split")):
            values[key].append(re.sub(r"@(\w+)", lambda m: args[m[1]], fragment))
    return re.sub(r"@(\w+)", lambda m: "".join(values[m[1]]), galaxy("WaitOverlay48"))


def bind_overlay(worker, owner, fields, overlay, overlays):
    """Include the relocated constructors in the bank schema fingerprint."""
    if overlay:
        cell = dict(fields).get("uwOverlay48", "")
        if not cell.startswith("uwDataint"):
            raise ValueError("unbound anonymous overlay")
        overlays[owner] = (overlay, cell[6:])
        worker = "// Overlay recipe " + hashlib.sha256(repr(overlay).encode()).hexdigest() + "\n" + worker
    return worker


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
