"""Probe the shared parent pass on an individual action body."""
from ..frontend.recovery_ast import _analysis
from .pending_ui import scope


def pin(actions, source, worker=1):
    text, helper = scope(source).parked_parent(_analysis(), actions, worker)
    return text, helper or ()
