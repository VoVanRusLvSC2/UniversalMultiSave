"""Materialize the first unconditionally evaluated result of a suspending expression."""

from ..parser.lexer import pairs, tokens
from ..source import TYPES


def first_result(line, helpers, temp, local_indices=()):
    """Split a value call before its consumer without moving it across side effects."""
    stream = list(tokens(line))
    index = next(
        i
        for i, t in enumerate(stream[:-1])
        if t.text in helpers and stream[i + 1].text == "("
    )
    name = stream[index].text
    kind = helpers[name][0]
    start = (
        2
        if len(stream) > 2 and stream[0].kind == "name" and stream[1].text == "="
        else 0
    )
    # Fields and simple indices private to this frame keep their destination
    # across a suspended RHS. Global indices and effectful subscripts do not.
    if not start and stream[0].kind == "name":
        pos = 1
        while pos < index:
            if pos + 1 < index and stream[pos].text == "." and stream[pos+1].kind == "name":
                pos += 2
            elif (pos + 2 < index and stream[pos].text == "[" and stream[pos+2].text == "]"
                  and (stream[pos+1].text.isdecimal() or stream[pos+1].text in local_indices)):
                pos += 3
            else:
                break
        if pos > 1 and pos < index and stream[pos].text == "=":
            start = pos + 1
    # A direct assignment or standalone call goes through normal argument lowering.
    if any(t.text in ("{", "}") for t in stream[:index]):
        raise ValueError(f"conditional expression containing {name}")
    parens = [t for t in stream if t.text not in ("{", "}")]
    close = pairs(parens)[index + 1]
    if start <= 2 and index == start and close == len(stream) - 2 and stream[-1].text == ";":
        return None
    if kind not in TYPES or stream[0].text in ("else", "while", "for", "do", "switch"):
        raise ValueError(f"unsupported suspending expression in {name}")
    # Parentheses and first arguments do not read any state. Moving a call across
    # a variable read, a comma, a conditional operand or a completed call is unsafe.
    for i in range(start, index):
        token = stream[i]
        if token.text in ("(", "!", "~", "-", "+"):
            continue
        if (
            token.kind == "name"
            and stream[i + 1].text == "("
            and token.text not in helpers
        ):
            continue
        raise ValueError(f"conditional or reordered call to {name}")
    a = stream[index].start
    b = parens[close].end
    return kind, f"{temp} = {line[a:b]};", line[:a] + temp + line[b:]
