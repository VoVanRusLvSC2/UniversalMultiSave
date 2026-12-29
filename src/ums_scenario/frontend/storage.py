"""Memoize immutable rows after the native declaration pass."""
from functools import lru_cache

from .recovery_ast import _analysis


@lru_cache(maxsize=3)
def storage(source, external_sizes=(), *, all_globals=False, allow_fragment=False):
    rows = _analysis().declarations(source, list(external_sizes), all_globals, allow_fragment)
    if rows is None:
        return None
    return tuple((path, kind, tuple(axes)) for path, kind, axes in rows)
