"""Pass Recovery call sites to the native catalog projection and audit."""
import json

from ..frontend.recovery_ast import _parser_input, _query, _signatures
from ..native import core

WRITERS = frozenset(core.CATALOG_WRITERS)
_NAMES = json.dumps(sorted(WRITERS | {"UMSX_" + name for name in WRITERS}))


def _sites(source):
    if not any(writer in source for writer in WRITERS):
        return "[]"
    return _query("umsCatalogTargets", _parser_input(source), _NAMES)


def targets(source):
    sites = _sites(source)
    return None if sites is None else json.loads(core.catalog_writes(sites))


def overlaps(source, *catalogs):
    sites = _sites(source)
    if sites is None:
        return dict(parsed=False, counts={}, sites=[])
    effects = [
        (effect.get("reference") or "", effect.get("upgrade") or "<inherited>")
        for catalog in catalogs for effect in catalog.get("upgradeEffects", ())
    ]
    return json.loads(core.catalog_overlaps(sites, effects))


def prime_plan(source):
    sites = _sites(source)
    if sites is None:
        return [], ["CatalogReview\tAST diagnostics prevented early catalog sampling"]
    if sites == "[]":
        return [], []
    return core.catalog_prime(sites, _signatures())
