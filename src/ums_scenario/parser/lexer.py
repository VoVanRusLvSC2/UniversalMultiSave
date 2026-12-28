"""Tokenize without interpreting a call inside a comment or literal."""

from collections import OrderedDict
import os
import re
from threading import Lock
from dataclasses import dataclass

TOKEN = re.compile(
    r'(?P<space>\s+)|(?P<comment>//[^\n]*|/\*[\s\S]*?\*/)|(?P<string>"(?:\\.|[^"\\])*")|(?P<name>[a-zA-Z_]\w*)|(?P<number>\d+(?:\.\d*)?)|(?P<operator>==|!=|>=|<=|&&|\|\||\S)'
)


@dataclass(frozen=True, slots=True)
class _PythonToken:
    kind: str
    text: str
    start: int
    end: int
    line: int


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


def _python_scan(source):
    line = 1
    for match in TOKEN.finditer(source):
        kind = match.lastgroup
        text = match[0]
        if kind == "space" or kind == "comment":
            line += text.count("\n")
            continue
        start = match.start()
        if text == '"' or (text == "/" and source.startswith("/*", start)):
            raise ValueError(f"Unterminated literal or comment on line {line}")
        yield _PythonToken(kind, text, start, match.end(), line)
        # Names, numbers and operators cannot contain newlines.
        if kind == "string":
            line += text.count("\n")


def _python_pairs(items):
    stack = []
    match = {}
    close = {")": "(", "]": "[", "}": "{"}
    opening = frozenset(close.values())
    for i, tok in enumerate(items):
        if tok.text in opening:
            stack.append(i)
        elif tok.text in close:
            if not stack or items[stack[-1]].text != close[tok.text]:
                raise ValueError(f"Unexpected {tok.text} on line {tok.line}")
            j = stack.pop()
            match[i] = j
            match[j] = i
    if stack:
        raise ValueError(f"Unclosed block on line {items[stack[-1]].line}")
    return match

# Keep source-only builds usable while migrating the host. A broken or
# incompatible installed binary must fail loudly rather than change backend.
try:
    from ._ums_native import Token, scan as _scan, pairs
except ModuleNotFoundError as error:
    if error.name != __package__ + "._ums_native" or os.getenv("UMS_REQUIRE_RUST") == "1":
        raise
    Token, _scan, pairs = _PythonToken, _python_scan, _python_pairs
