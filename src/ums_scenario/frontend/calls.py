"""Call nodes retain original offsets, including nested argument ranges."""
from dataclasses import dataclass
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


def calls(source):
    ts = list(tokens(source))
    links = pairs(ts)
    for i, t in enumerate(ts[:-1]):
        if t.kind != "name" or ts[i+1].text != "(":
            continue
        stop = links[i+1]
        j = begin = i+2
        args = []
        while j < stop:
            if ts[j].text == ",":
                args.append(source[ts[begin].start:ts[j-1].end])
                begin = j+1
            j = links[j]+1 if ts[j].text in ("(", "[", "{") else j+1
        if begin < stop:
            args.append(source[ts[begin].start:ts[stop-1].end])
        yield Call(t.text, t.line, t.start, ts[stop].end, tuple(args), i, stop+1)
