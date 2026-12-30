"""Adapt the native panel recipes to the existing host registry."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def families(rows):
    return {field: (owner, body, tuple(children)) for field, owner, body, children in rows}


def retain_labels(source, others):
    body, rows, labels, _ = core.retained_panels(_analysis(), source, others, None)
    return body, families(rows), labels
