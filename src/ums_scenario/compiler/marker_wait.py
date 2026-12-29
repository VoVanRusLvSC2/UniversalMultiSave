"""Probe delayed marker binding using the same Rust pass as the compiler."""
from ..native import core
from ..frontend.recovery_ast import _analysis


def marker_resume(actions, markers, timed=()):
    return core.delayed_marker(_analysis(), actions, set(markers), set(timed))
