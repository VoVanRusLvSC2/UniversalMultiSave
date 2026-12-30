"""Prove callback lifetimes across the map and its local mod dependencies."""

from ..frontend.recovery_ast import _analysis
from .call_graph import current_effects
from ..native import core
from ..pack import ADAPTER


def prove_bindings(code, roots, mods, imported, aliases, warnings, session_modes=None, waits=None, loops=None):
    """Only extend the permanent registry for already bound library fields."""
    if not imported:
        return {}
    # Region aliases contain integer IDs and cannot own a trigger callback.
    groups = {name: set(ids) for name, ids in aliases.items()
              if ids and all(isinstance(value, str) for value in ids)}
    handlers, modes, risks, reports, plans = core.library_registry(
        _analysis(), current_effects(), (roots, mods, ADAPTER), code, imported,
        (groups, session_modes is not None, waits is not None, loops is not None),
    )
    result = {key: [callback, events] for key, callback, events in handlers}
    warnings.extend(reports)
    if waits is not None:
        waits.update(risks)
    if session_modes is not None:
        session_modes.update(modes)
    if loops is not None and plans:
        from .library_loops import unpack
        loops.update(unpack(plans))
    return result
