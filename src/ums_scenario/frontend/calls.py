"""Call nodes retain original offsets, including nested argument ranges."""
from dataclasses import dataclass, field
from ..parser.lexer import tokens, pairs


@dataclass(frozen=True)
class Call:
    name: str
    line: int
    start: int
    end: int
    args: tuple
    index: int
    after: int
    spans: tuple = field(default=(), compare=False, repr=False)


def calls(source, *, prefix=None):
    ts = list(tokens(source))
    links = pairs(ts)
    last = len(ts)-1
    for i, t in enumerate(ts):
        if t.kind != "name" or i == last or ts[i+1].text != "(":
            continue
        if prefix is not None and not t.text.startswith(prefix):
            continue
        stop = links[i+1]
        j = begin = i+2
        spans = []
        while j < stop:
            if ts[j].text == ",":
                spans.append((ts[begin].start,ts[j-1].end))
                begin = j+1
            j = links[j]+1 if ts[j].text in ("(", "[", "{") else j+1
        if begin < stop:
            spans.append((ts[begin].start,ts[stop-1].end))
        args = tuple(source[a:b] for a,b in spans)
        yield Call(t.text, t.line, t.start, ts[stop].end, args, i, stop+1, tuple(spans))
