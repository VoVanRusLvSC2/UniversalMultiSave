"""Expose the Rust cell partition and publish selectors for surviving owners."""
from ..native import core


selector = core.cell_selector
definition = core.cell_definition


def candidates(tree, owners, dimensions, raw):
    return core.cell_candidates(tree.get("widgets") or {}, owners, dimensions, raw)


def bind_ranges(choices, raw, lines, report):
    definitions, ranges = core.cell_emit(choices, raw)
    lines.extend(definitions)
    report.extend(ranges)
