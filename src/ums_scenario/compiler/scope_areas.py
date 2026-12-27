"""Immutable lookup domains mixing placed handles and the whole-map query."""

from itertools import groupby

from ..presentation import binding_key
from ..source import shape
from ..templates import galaxy


def bind(scopes, rows, report, candidates, geometries):
    for name, kind, loops in rows:
        if kind != "region" or name not in candidates or name in geometries:
            continue
        ids = scopes.get(shape(name))
        if not ids or any(idx != f"i{n}" or not str(size).isdecimal() or int(size)<1
                          for n, (idx, size) in enumerate(loops)):
            continue
        domain = ",".join(map(str, ids))
        dims = ",".join(str(size) for _, size in loops) or "-"
        geometries[name] = "Scope50:" + domain
        report[candidates[name]] = (f"Supported\tregion\t{name}\tRead-only map scope. "
                                    "Null, whole map and manifest identity checked.")
        report.append(f"ScopeRegion50\tregion\t{name}\t{domain}\t{dims}")


def render(name, domain):
    """Compress only consecutive IDs. Gaps are invalid even in the current revision."""
    ids = list(map(int, domain.split(",")))
    if ids != sorted(set(ids)) or ids[0]<0 or ids[-1]>2147483645:
        raise ValueError(f"Bad region domain for {name}")
    tests = []
    for _, run in groupby(enumerate(ids), lambda x:x[1]-x[0]):
        keys = [n+2 for _,n in run]
        match = f"code=={keys[0]}" if len(keys)==1 else f"code>={keys[0]} && code<={keys[-1]}"
        tests.append(f"    if ({match}) {{ return true; }}")
    return galaxy("ScopeRegion50").replace("@key", binding_key(name,"region")).replace("@domain","\n".join(tests))
