"""Adapt permanent panel children and their XML anchors to the native planner."""
from typing import NamedTuple

from ..frontend.recovery_ast import index
from ..native import core


class StockPart(NamedTuple):
    path: str
    panel: str
    kind: str
    slots: str
    offset: int
    width: int
    low: int
    high: int

    def guard(self, before):
        return core.stock_attachment(self, before)


def bind(source, rows, panels, slots, triggers, shared, imports, report, checks, readbacks):
    if not panels or not slots:
        return []
    parts = index(source)["widgets"].get("stockParts", ())
    if not parts:
        return []
    facts = [(field, host, kind, base, offset, tuple(loop) if loop else None, writes, chain)
             for field, host, kind, base, offset, loop, writes, *chain in parts]
    owners = {key for key, panel in panels.items() if len(panel) == 2}
    cells = {key: {i for i, _ in plan.cells} for key, plan in slots.items()}
    result = []
    for row, message, note, values in core.stock_children(
            rows, (triggers, shared, set(imports)), report, facts, owners, cells):
        part = StockPart(*values)
        report[row] = message
        report.append(note)
        checks.append(part.guard(True))
        readbacks.append(part.guard(False))
        result.append(note)
    return sorted(result)
