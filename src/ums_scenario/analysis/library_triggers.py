"""Prove callback lifetimes across the map and its local mod dependencies."""

from ..frontend.recovery_ast import _analysis
from .call_graph import current_effects
from ..native import core
from .external_state import read_member


def prove_bindings(code, roots, mods, imported, aliases, warnings, session_modes=None, waits=None, loops=None):
    """Only extend the permanent registry for already bound library fields."""
    if not imported:
        return {}
    files = dict(core.library_scripts(code, roots, mods, read_member))
    # Region aliases contain integer IDs and cannot own a trigger callback.
    groups = {name: set(ids) for name, ids in aliases.items()
              if ids and all(isinstance(value, str) for value in ids)}
    handlers, modes, risks, reports = core.library_registry(
        _analysis(), current_effects(), list(files.items()), code, imported,
        (groups, session_modes is not None, waits is not None),
    )
    result = {key: [callback, events] for key, callback, events in handlers}
    warnings.extend(reports)
    if waits is not None:
        waits.update(risks)
    if session_modes is not None:
        session_modes.update(modes)
    if loops is not None and risks:
        from .library_loops import candidates
        loops.update(candidates(files, code, result, imported, risks))
    return result
