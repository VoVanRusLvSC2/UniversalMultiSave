"""Adapt layout claims to the native XML and Recovery ownership checks."""
from ..frontend.recovery_ast import _analysis
from ..native import core
from ..pack import ADAPTER


def _hooks(layouts):
    return [(field, [(bool(axes), kind, path) for axes, kind, path in items])
            for field, items in layouts.items()]


def external(roots, layouts, code, providers):
    return core.external_layouts(
        _analysis(), ADAPTER, roots, _hooks(layouts), code, list(providers.items()))


def routes(layouts, docs):
    return core.library_layouts(_hooks(layouts), docs)


def isolated(candidates, sources):
    return core.library_passive(_analysis(), sources, candidates)
