"""Transfer verified asynchronous visual factories across wait boundaries."""
from contextlib import contextmanager
from contextvars import ContextVar
import json

from ..frontend.recovery_ast import _worker_parser, _parser_input

_FACTORIES = ContextVar("visual_factories",default={})


@contextmanager
def timed_factories(source, delays):
    facts={}
    if delays and "libNtve_gf_CreateModelWithPointFacing" in source:
        vm,_=_worker_parser()
        result=vm.get("umsTimedModels")(_parser_input(source),json.dumps(sorted(delays)))
        for fn,types,pos in json.loads(result or "[]"):
            facts[fn]=types,pos
    token=_FACTORIES.set(facts)
    try:
        yield
    finally:
        _FACTORIES.reset(token)


def timed_models():
    return _FACTORIES.get()
