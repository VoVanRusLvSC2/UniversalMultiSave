"""Adapt Recovery arrays to the native startup planner and schema."""
from typing import NamedTuple

from ..frontend.recovery_ast import index
from ..native import core


class StockSlots(NamedTuple):
    width: int
    kind: str
    sized: bool
    cells: tuple[tuple[int, str], ...]

    def symbol(self, field):
        return core.stock_layout_symbol(field)

    def render(self, field):
        return core.stock_layout(field, self, 0)

    def guard(self, field, phase):
        return core.stock_layout(field, self, phase)


def bind(source, rows, routes, triggers, includes, report, positioned, excluded, imports=()):
    if not routes or "DialogControlHookupStandard" not in source:
        return {}
    tree = index(source)
    slots = tree.get("widgets", {}).get("stockSlots", ())
    if tree.get("errors") or not slots:
        return {}
    facts = [(name, width, sized, chain) for name, width, sized, _, *chain in slots]
    bindings = {path: [tuple(rule) for rule in rules] for path, rules in routes}
    changes = core.stock_arrays(rows, (triggers, includes, set(imports)), report, facts,
                                bindings, set(tree["positionedLayouts"]), excluded)
    plans = {}
    for row, message, note, (path, (width, kind, sized, cells)) in changes:
        plans[path] = StockSlots(width, kind, sized, tuple(cells))
        positioned.add(path)
        report[row] = message
        report.append(note)
    return plans
