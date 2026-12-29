"""Immutable lookup domains mixing placed handles and the whole-map query."""

from itertools import groupby

from ..presentation import binding_key
from ..templates import galaxy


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
