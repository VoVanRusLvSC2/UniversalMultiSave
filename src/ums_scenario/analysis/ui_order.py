"""Preserve non-UI slots while applying ordered UI dependencies."""
from ..native import core


schedule = core.schedule


def reorder(rows, dependencies, *, preserve_valid):
    moves = schedule([row[0] for row in rows], list(dependencies), preserve_valid)
    if not moves and preserve_valid:
        return rows
    result = list(rows)
    for destination, source in moves:
        result[destination] = rows[source]
    return result
