"""Apply validated visual constructor and ownership evidence from Recovery."""
from ..native import core
from ..frontend.recovery_ast import _analysis


def borrowed_actors(actions, declarations):
    return core.borrowed_actors(_analysis(), actions, declarations)


def visual_factories(original, files, state):
    """Retire private cleanup parameters only after the whole rewrite passes."""
    paths = list(files)
    timed, replacement = _analysis().visual_factories(
        original, state.timed_effects, list(files.values()))
    if replacement:
        index, source, retired = replacement
        fields = set(retired)
        files[paths[index]] = source
        state.rows[:] = [row for row in state.rows if row[0] not in fields]
        state.warnings.extend(
            f"TransientArgument\tactor\t{name}\tPrivate cleanup parameter transferred to its invocation"
            for name in retired)
    return timed
