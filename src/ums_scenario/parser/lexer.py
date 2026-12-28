"""Tokenize without interpreting a call inside a comment or literal."""

from collections import OrderedDict
import os
import re
from threading import Lock

from ..native import map_core

TOKEN = re.compile(
    r'(?P<space>\s+)|(?P<comment>//[^\n]*|/\*[\s\S]*?\*/)|(?P<string>"(?:\\.|[^"\\])*")|(?P<name>[a-zA-Z_]\w*)|(?P<number>\d+(?:\.\d*)?)|(?P<operator>==|!=|>=|<=|&&|\|\||\S)'
)


core = map_core()
Token, _scan, pairs = core.Token, core.scan, core.pairs


# Keep only exhausted, immutable token streams. A caller stopping early
# must neither populate a truncated entry nor force a scan of the suffix.
# Reserve room for two large source revisions during rewriting. The source
# charge below also bounds retained comments, literals and whitespace.
_TOKEN_LIMIT = 900_000
_recent = OrderedDict()
_lock = Lock()
_count = 0


def tokens(source):
    global _count
    if len(source) < 4096 or len(source) > 3_000_000 or os.getenv("UMS_AST_CACHE") == "off":
        yield from _scan(source)
        return
    with _lock:
        prior = _recent.get(source)
        if prior is not None:
            _recent.move_to_end(source)
    if prior is not None:
        yield from prior[0]
        return

    result = []
    cost = len(source) // 48
    for token in _scan(source):
        if result is not None:
            cost += 1
            if cost > _TOKEN_LIMIT:
                result = None
            else:
                result.append(token)
        yield token
    if result is not None:
        with _lock:
            if source not in _recent:
                while _recent and _count + cost > _TOKEN_LIMIT:
                    _count -= _recent.popitem(last=False)[1][1]
                _recent[source] = (result, cost)
                _count += cost
