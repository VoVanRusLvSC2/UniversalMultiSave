from dataclasses import dataclass
import re

TOKEN = re.compile(
    r'(?P<space>\s+)|(?P<comment>//[^\n]*|/\*[\s\S]*?\*/)|(?P<string>"(?:\\.|[^"\\])*")|(?P<name>[a-zA-Z_]\w*)|(?P<number>\d+(?:\.\d*)?)|(?P<operator>==|!=|>=|<=|&&|\|\||\S)'
)

TRIVIA = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"', re.DOTALL)

def source_views(text):
    clean = TRIVIA.sub(lambda m: re.sub(r"[^\n]", " ", m[0]), text)
    masked = TOKEN.sub(lambda m: re.sub(r"[^\r\n]", " ", m[0])
                       if m.lastgroup == "comment" and m[0].startswith("/*") else m[0], text)
    return clean, masked


@dataclass(frozen=True, slots=True)
class _PythonToken:
    kind: str
    text: str
    start: int
    end: int
    line: int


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
