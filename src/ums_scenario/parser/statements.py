"""Mutable view for compiler passes that still edit Galaxy statements in Python."""
from dataclasses import dataclass

from ..native import core


@dataclass(slots=True)
class Statement:
    header: str
    line: int
    children: list | None = None


def parse(source):
    rows = core.statement_tree(source)
    result = []
    stack = [(len(rows), result)]
    for index, (header, line, end) in enumerate(rows):
        while stack[-1][0] <= index:
            stack.pop()
        node = Statement(header, line, None if end is None else [])
        stack[-1][1].append(node)
        if end is not None:
            stack.append((end, node.children))
    return result


def canonical(nodes):
    """Use explicit subtree ends so deeply nested input needs no Python recursion."""
    rows = []
    stack = [(iter(nodes), None)]
    while stack:
        items, parent = stack[-1]
        node = next(items, None)
        if node is None:
            stack.pop()
            if parent is not None:
                rows[parent] = (*rows[parent][:2], len(rows))
            continue
        if node.children is not None:
            stack.append((iter(node.children), len(rows)))
        rows.append((node.header, node.line, None))
    yield from core.canonical_statements(rows)
