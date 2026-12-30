"""Pass descriptor proofs to Recovery for a separate script isolation check."""
import json

from ..frontend.recovery_ast import _query, _parser_input
from ..native import core
from ..pack import ADAPTER


def documents(roots):
    return core.library_descriptors(roots, ADAPTER)


def routes(layouts, docs):
    hooks = [(field, [(bool(axes), kind, path) for axes, kind, path in items])
             for field, items in layouts.items()]
    return core.library_layouts(hooks, docs)


def isolated(candidates, sources):
    if not candidates:
        return {}
    source = _parser_input("\n".join(sources))
    found = json.loads(_query("umsPassiveLayouts", source, json.dumps(candidates)))
    requests = dict(candidates)
    return {key: requests[key] for key in found}
