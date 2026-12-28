"""Call nodes retain original offsets, including nested argument ranges."""
from dataclasses import dataclass, field
from ..native import core
# Public token helpers are also consumed by timer and panel lowering.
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
    # Tuple prefixes use the same Rust parser with a post-filter.
    selector = prefix if isinstance(prefix, str) else ""
    for name, line, start, end, index, after, spans in core.call_sites(source, selector):
        if prefix is not None and not name.startswith(prefix):
            continue
        args = tuple(source[a:b] for a, b in spans)
        yield Call(name, line, start, end, args, index, after, tuple(spans))


def statements(source, name):
    """Return complete direct call statements and a literal first argument if present."""
    return core.statements(source, name)
