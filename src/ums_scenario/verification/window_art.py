"""Fingerprint the actual guarded constructor before packaging."""
from ..native import core
from ..parser.lexer import tokens
from ..presentation import binding_key


_fingerprint = core.art_fingerprint


def describe(parent, recipe):
    from ..compiler.dialogs import guarded_recipe
    body = guarded_recipe(recipe, binding_key(parent, "Dialog"))
    return _fingerprint([t.text for t in tokens(body)])
