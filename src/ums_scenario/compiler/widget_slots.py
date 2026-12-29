"""One ownership decision for capture, preparation and animation dispatch."""
from dataclasses import dataclass

from ..native import core


@dataclass(frozen=True)
class WidgetSlot:
    """Runtime identity of a registered field. An absent slot never exposes an ID."""

    kind: str
    parent: str = ""
    branches: int = 0
    borrowed: bool = False
    replay_parent: str = ""
    panel: tuple = ()
    ordinal: int = -1
    root_dialog: str = ""

    def owns(self, key, handle):
        return core.slot_owns(self, key, handle)

    def guard(self, statement, handle, save):
        return core.slot_guard(self, statement, handle, save)


def resolve_slots(rows, scripts, observed, isolated, gaps, scalar, conflicts,
                  report, checks, stock_checks, position_links):
    entries, notes, before, after, links, surfaces, stamps = core.widget_plan(
        rows, scripts, observed, isolated, gaps, scalar, conflicts
    )
    report.extend(notes)
    checks.extend(before)
    stock_checks.extend(after)
    position_links.extend(links)
    slots = {
        path: WidgetSlot(kind, parent, branches, borrowed, replay, panel or (),
                         rank if rank is not None else -1, root)
        for path, (kind, parent, branches, borrowed, replay, panel, rank, root) in entries
    }
    signatures = {key: (shell, *grid) if grid else shell
                  for key, (shell, grid) in stamps.items()}
    return slots, surfaces, signatures
