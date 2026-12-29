"""Apply a validated Galaxy and GUI edit plan to the host's live editor nodes."""
from . import editor_transaction as editor

from .analysis.actions import SCRIPT_ACTIONS
from .frontend.recovery_ast import _analysis
from .keys import binding_key
from .native import core

OBSERVERS = frozenset(SCRIPT_ACTIONS)
unit_animations = core.unit_animations
index_table_names = core.index_table_names
placed_actions = core.placed_actions


def presentation_token(fn, args):
    return core.presentation_token(_analysis(), fn, args)


def _placed_ids(doodads):
    return [n for n in doodads if type(n) is int and 0 < n <= 2147483647]


def observe_actions(body, recipes, counts, actors, vision=False, doodads=()):
    transformed, commands, handles, observations = core.observe_actions(
        _analysis(), body, bool(vision), _placed_ids(doodads)
    )
    recipes.update(commands)
    actors.update(handles)
    for name in observations:
        counts[name] = counts.get(name, 0) + 1
    return transformed


def gate_events(root, code, library=""):
    script, count, patches = core.gate_events(editor.snapshot(root), code, library)
    editor.apply(root, patches)
    return script, count


def visual_bindings(root, code, runtime, cinema, vision=False, doodads=()):
    settings = bool(cinema), bool(vision), _placed_ids(doodads)
    script, workers, repaint, report, patches = core.visual_bindings(
        _analysis(), editor.snapshot(root), code, runtime, settings
    )
    editor.apply(root, patches)
    return script, workers, repaint, report


def observed_adapter(source):
    return core.observed_calls(_analysis(), source, True)


def observed_calls(source):
    return core.observed_calls(_analysis(), source, False)
