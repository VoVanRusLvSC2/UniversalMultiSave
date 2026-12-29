"""Adapt editor trigger identities to native creation and ownership checks."""
from ..native import core


def trigger_ids(root, source, inferred=None, revision=None):
    from ..frontend.storage import storage

    labels = inferred or {}
    gui = [
        (node.findtext("Identifier") or labels.get(node.get("Id")) or "", node.get("Id", ""))
        for node in root.findall("Element[@Type='Trigger']") if node.find("Disabled") is None
    ]
    rows = (storage(source) or ()) if revision and "gt_" in source else ()
    return core.trigger_identities(source, gui, rows, revision or "")


def ownership(source, roots):
    return core.member_ownership(source, set(roots))
