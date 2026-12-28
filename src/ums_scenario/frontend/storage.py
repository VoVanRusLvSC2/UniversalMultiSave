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
    if core is not None:
        rows = core.expand_fields(encoded)
        return tuple((path, kind, tuple(axes)) for path, kind, axes in rows)
    return _reference_storage(*json.loads(encoded))


def _reference_storage(roots, structures, aliases):
    records=dict(structures)
    named={name:(kind,dims) for name,kind,dims in aliases}

    def visit(decl,prefix="",loops=(),seen=()):
        name,kind,dims=decl
        path=prefix+name
        while kind in named:
            if kind in seen:
                raise ValueError(f"Recursive Galaxy alias at {path}")
            seen=seen+(kind,)
            kind,extra=named[kind]
            dims=dims+extra
        for size in dims:
            if size is None or size<=0 or size>2147483647:
                yield path,"DynamicArray",loops
                return
            cursor="i"+str(len(loops))
            loops=loops+((cursor,str(size)),)
            path+=f"[{cursor}]"
        if kind in records and kind not in seen:
            for field in records[kind]:
                yield from visit(field,path+".",loops,seen+(kind,))
        else:
            yield path,kind,loops

    return tuple(row for root in roots for row in visit(root))
