"""Apply a complete native actor plan only after all script ranges agree."""
from ..frontend.recovery_ast import _analysis
from ..native import core


def _publish(state, owners, conditional):
    state.actor_owners.update(owners)
    state.conditional_actors.update(conditional)


def observe_actors(files, runtime, state):
    if not files:
        return runtime
    actors = [path for path, kind, _ in state.rows if kind == "actor"]
    result = core.include_actors(_analysis(), list(files.values()), runtime, actors)
    if result:
        i, script, runtime, owners, conditional = result
        files[tuple(files)[i]] = script
        _publish(state, owners, conditional)
    return runtime


def observe_map_actors(files, code, runtime, original, state, repaint=""):
    if state.actor_owners or state.conditional_actors:
        return code, runtime
    result = core.map_actors(_analysis(), list(files.values()), code, runtime, original,
                             sorted(state.external_sizes.items()), repaint)
    if result:
        code, runtime, owners, conditional = result
        _publish(state, owners, conditional)
    return code, runtime
