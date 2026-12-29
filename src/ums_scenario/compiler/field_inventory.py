"""Project native inventory decisions into ordered inputs for the emitters."""
from __future__ import annotations

from collections.abc import Collection, Mapping
from dataclasses import dataclass
from typing import TYPE_CHECKING

from . import ui_candidates
from ..native import core

if TYPE_CHECKING:
    from ..analysis.globals import ScriptState
    from .displaced import Handoffs
    from .window_templates import WindowPlan


@dataclass(frozen=True, slots=True)
class Declarations:
    source: str
    expanded: bool
    scripts: ScriptState
    script_paths: Collection
    named: Collection
    pins: Mapping
    unused: Collection
    other: Mapping | None
    owners: Mapping
    hints: Mapping
    stock: Collection
    managed_fields: Mapping
    unit_fields: Collection
    manual: dict


@dataclass(frozen=True, slots=True)
class Lifetime:
    single_use: Collection
    destroyed: Collection
    destroyed_all: Collection
    empty_handles: Mapping
    reset_members: Mapping
    goals: Collection
    member_goals: Mapping
    visual_paths: Collection
    startup_timers: Collection
    timer_ui: WindowPlan
    boards: Collection
    retiring_boards: Collection
    checked_boards: Collection
    cinema: bool


@dataclass(frozen=True, slots=True)
class Subscriptions:
    destroyed: Collection
    persistent: Mapping
    factories: Mapping
    timer_filters: Mapping
    batch_handlers: Mapping
    clock_keys: Mapping
    range_points: Mapping
    region_events: Mapping
    player_events: Mapping


@dataclass(frozen=True, slots=True)
class Widgets:
    ui_retirement: Mapping
    art_windows: Collection
    builders: Mapping
    private: Collection
    shell_claims: Collection
    image_recipes: Mapping

    # Candidate is a str subclass used by the remaining GUI proof passes.
    registered = staticmethod(ui_candidates.registered)

    @staticmethod
    def window(path, isolated):
        return ui_candidates.window(path, isolated=isolated)


@dataclass(frozen=True, slots=True)
class Regions:
    sources: Mapping
    startup_fields: Mapping
    batch_fields: Collection
    handoffs: Handoffs | None

    def probe(self, path, decl, notes):
        from .rectangle_sites import bind
        return bind(path, decl.source, self.handoffs, decl.scripts, notes)


@dataclass(frozen=True, slots=True)
class Inventory:
    rows: list
    absent: set
    derived: dict
    fixed_triggers: dict
    immediate: dict
    tick_triggers: set
    managed_triggers: dict
    isolated: dict
    live_fields: dict
    dormant: dict
    empty_controls: set
    observed: set
    grids: set
    bindings: dict
    geometries: dict
    region_args: dict
    placed_fields: set
    dynamic_regions: set
    dispatch_candidates: dict[int, int]


def project(inputs, decl, life, widgets, events, regions, report):
    data, units = core.classify_fields(inputs, decl, life, widgets, events, regions, report)
    return Inventory(**data), units
