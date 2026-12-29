"""Bind a suspended window local to a control that survives for the whole match."""

from ..native import core


def rebind(runtime, panels):
    """Edit only a unique compiler-generated spill reload in the confirmed owner."""
    if not panels:
        return runtime
    return core.rebind_panels(runtime, [(str(owner), local, child) for owner, local, child, *_ in panels])
