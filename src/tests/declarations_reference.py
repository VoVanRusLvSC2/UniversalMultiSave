"""Legacy global declaration reader for parity checks."""
from ums_scenario.parser.lexer import tokens, pairs


def declarations(source):
    """Walk top-level declarations. Skip whole bodies, prototypes and initializers."""
    stream = list(tokens(source))
    match = pairs(stream)
    i = 0
    while i < len(stream):
        if stream[i].text == "include" and i + 1 < len(stream):
            i += 2
            continue
        if stream[i].text == ";":
            i += 1
            continue
        start = i
        while i < len(stream) and stream[i].text not in (";", "{"):
            i = match.get(i, i) + 1
        if i >= len(stream):
            return
        if stream[i].text == "{":
            if stream[start].text == "struct" and i == start + 2:
                yield (
                    "struct",
                    stream[start + 1].text,
                    source[stream[i].end : stream[match[i]].start],
                    None,
                )
            i = match[i] + 1
            continue
        end = i
        i += 1
        if stream[start].text == "const":
            if (
                start + 4 < end
                and stream[start + 1].text == "int"
                and stream[start + 3].text == "="
            ):
                yield (
                    "const",
                    stream[start + 2].text,
                    (),
                    [t.text for t in stream[start + 4 : end]],
                )
            continue
        if stream[start].text in ("native", "typedef", "return"):
            continue
        kind = stream[start].text
        j = start + 1
        # References are not plain values. Preserve the declaration in the
        # report rather than silently dropping the whole field.
        if (
            kind in {"funcref", "structref", "arrayref"}
            and j < end
            and stream[j].text == "<"
        ):
            while j < end and stream[j].text != ">":
                j += 1
            j += 1
        dimensions = []
        while j < end and stream[j].text == "[":
            dimensions.append([t.text for t in stream[j + 1 : match[j]]])
            j = match[j] + 1
        if j >= end or stream[j].kind != "name":
            continue
        if j + 1 < end and stream[j + 1].text == "(":
            continue
        while j < end and stream[j].kind == "name":
            yield kind, stream[j].text, dimensions, None
            j += 1
            while j < end and stream[j].text != ",":
                j = match.get(j, j) + 1
            j += 1


def extent(expr, constants):
    """Accept positive literal sizes and checked sums of named integer constants."""
    if len(expr) % 2 == 0:
        return None
    size = 0
    for i in range(0, len(expr), 2):
        atom = expr[i]
        n = int(atom) if atom.isdecimal() and len(atom) < 10 else constants.get(atom)
        if n is None or (i and expr[i - 1] not in ("+", "-")):
            return None
        size += -n if i and expr[i - 1] == "-" else n
    return size if 0 < size <= 2147483647 else None
