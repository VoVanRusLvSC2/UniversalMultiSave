"""Map-owned globals and nested members. Dimensions come from the Recovery AST."""
from functools import lru_cache
import json

from ..native import core
from .recovery_ast import _parser_input, _worker_parser


@lru_cache(maxsize=3)
def storage(source, external_sizes=()):
    vm,_=_worker_parser()
    encoded=vm.get("umsStorage")(_parser_input(source),json.dumps(external_sizes))
    if not encoded:
        return None
    rows = core.expand_fields(encoded)
    return tuple((path, kind, tuple(axes)) for path, kind, axes in rows)
