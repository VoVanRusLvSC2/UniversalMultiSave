"""Tokenize without interpreting a call inside a comment or literal."""

import re
from dataclasses import dataclass

TOKEN = re.compile(
    r'(?P<space>\s+)|(?P<comment>//[^\n]*|/\*[\s\S]*?\*/)|(?P<string>"(?:\\.|[^"\\])*")|(?P<name>[a-zA-Z_]\w*)|(?P<number>\d+(?:\.\d*)?)|(?P<operator>==|!=|>=|<=|&&|\|\||\S)'
)


@dataclass(frozen=True, slots=True)
class Token:
    kind: str
    text: str
    start: int
    end: int
    line: int


def tokens(source):
    line = 1
    for m in TOKEN.finditer(source):
        if m.lastgroup not in ("space", "comment"):
            if m[0] == '"' or (m[0] == "/" and source.startswith("/*", m.start())):
                raise ValueError(f"Unterminated literal or comment on line {line}")
            yield Token(m.lastgroup, m[0], m.start(), m.end(), line)
        line += m[0].count("\n")


def pairs(items):
    stack = []
    match = {}
    close = {")": "(", "]": "[", "}": "{"}
    for i, tok in enumerate(items):
        if tok.text in close.values():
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
