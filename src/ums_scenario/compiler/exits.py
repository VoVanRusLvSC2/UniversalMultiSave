"""Lower helper exits to a local structured scope without exiting the caller."""

import re

from ..parser.statements import Statement, canonical, parse
from ..source import clean


def exit_scope(body, target, flag):
    """Propagate a function exit through loops without changing continue or break."""
    tree = parse(body)

    def visit(nodes):
        for node in nodes:
            if node.children is None:
                match = re.fullmatch(r"return(?:\s+(.*?))?;", node.header)
                if not match:
                    yield node
                    continue
                value = match[1]
                if bool(value) != bool(target):
                    raise ValueError("invalid helper result")
                if target:
                    yield Statement(f"{target} = {value};", node.line)
                yield Statement(flag + " = true;", node.line)
                yield Statement("break;", node.line)
            else:
                yield Statement(node.header, node.line, list(visit(node.children)))
                if node.header.startswith(("for ", "while ", "do ")):
                    yield Statement(
                        f"if ({flag})", node.line, [Statement("break;", node.line)]
                    )

    if target and not tree:
        raise ValueError("missing result")
    text = "\n".join(canonical(list(visit(tree))))
    if re.search(r"\breturn\b", clean(text)):
        raise ValueError("unhandled return")
    return f"{flag} = false;\nwhile (true) {{\n{text}\nbreak;\n}}"
