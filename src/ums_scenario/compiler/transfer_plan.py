"""Resolved inputs shared by transfer, preflight, readback and callback assembly."""
from collections.abc import Collection, Mapping, Sequence
from dataclasses import dataclass

from ..analysis.globals import ScriptState
from ..analysis.ui_graph import UIGraph


@dataclass(frozen=True)
class FieldLayout:
    """Field paths, encoding and collision-free local names."""

    rows: list
    expanded: bool
    revision: str
    schema: str
    index_controls: bool
    color_runs: bool
    sparse: Collection
    absent: Collection
    derived: Collection
    conflicts: Collection
    labels: Mapping
    user_rows: Sequence
    scripts: ScriptState
    source: str
    cursor_tree: Mapping | None = None


@dataclass(frozen=True)
class UiBindings:
    """Live widget routes and mutually exclusive reconstruction strategies."""

    shared_recipes: Mapping
    aliases: Mapping
    isolated_io: bool
    hosts: Collection
    startup_arrays: Collection
    sites: Sequence
    copies: Collection
    seat_children: Collection
    shared: Mapping
    image_recipes: Mapping
    grids: Collection
    isolated: Mapping
    observed: Collection
    empty_controls: set
    dormant: Mapping
    click_ids: Collection
    widget_slots: Mapping
    unbound_cells: Mapping
    rebuild: Mapping
    scalar: Mapping
    loop_children: Mapping
    factory_positions: Collection
    reset_labels: Collection
    children: Mapping
    staged: Mapping
    frames: Mapping
    surface_plans: Mapping
    passive: Collection
    external_layouts: Collection
    transparent: Collection
    seat_pairs: Mapping
    paired: Mapping
    builders: Mapping
    private: Collection
    reset_parents: Collection
    positioned: Collection
    position_panels: Mapping
    graph: "UIGraph"
    raw_controls: Mapping
    decorations: Mapping
    live_links: Mapping
    displaced: Mapping


@dataclass(frozen=True)
class WorldBindings:
    """World, geometry, presentation and timer routes."""

    motion: Collection
    visuals: bool
    visual_paths: Collection
    table_visuals: bool
    track_boards: bool
    cinema: bool
    ai: bool
    geometries: Mapping
    bindings: Mapping
    placed_fields: Collection
    startup_fields: Mapping
    region_args: Mapping
    private_timers: Collection
    retire_timers: Collection
    window_clocks: Mapping
    owned_windows: Collection
    direct_windows: Mapping
    windows: Mapping
    checked_windows: Mapping
    startup_timers: Collection
    boards: Collection
    checked_boards: Collection
    goals: Collection
    destroyed_all: Collection
    member_goals: Collection = ()
    window_records: Collection = ()


@dataclass(frozen=True)
class EventBindings:
    """Trigger subscriptions, timer listeners and generated dispatch tables."""

    tables: Sequence
    fixed_triggers: Mapping
    managed_triggers: Mapping
    range_points: Mapping
    player_events: Mapping
    region_events: Mapping
    immediate: Collection
    reconnect: Mapping
    tick_triggers: Collection
    event_units: Collection


@dataclass(frozen=True)
class FieldOutput:
    """Accumulate emitted statements, deferred links and bank checks in dependency order."""

    checks: list
    report: list
    position_links: list
    stock_checks: list
