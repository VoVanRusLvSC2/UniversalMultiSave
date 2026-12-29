"""Project native inventory decisions into ordered inputs for the emitters."""
from __future__ import annotations

from collections.abc import Collection, Mapping
from dataclasses import dataclass, field
from typing import TYPE_CHECKING

from .ui_candidates import registered, window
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


@dataclass(frozen=True, slots=True)
class Regions:
    sources: Mapping
    startup_fields: Mapping
    batch_fields: Collection
    handoffs: Handoffs | None


@dataclass(frozen=True, slots=True)
class Inventory:
    report: list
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
    dispatch_candidates: dict[int, int] = field(default_factory=dict)


def apply_route(path, t, loops, route, decl: Declarations, events: Subscriptions,
                regions: Regions, out: Inventory) -> None:
    """Apply the native decision, retaining typed report slots for later proofs."""
    scripts = decl.scripts
    mode, dependency, notes = route
    if mode == "probe_rectangle":
        # Only commit instrumentation after the source editor confirms
        # every constructor site in the rewritten include.
        from .rectangle_sites import bind
        recipe = bind(path, decl.source, regions.handoffs, scripts, out.report)
        if recipe:
            mode, dependency, notes = core.rectangle_route(path, *recipe)
        else:
            mode, dependency = dependency, None
    if mode == "dispatch":
        out.dispatch_candidates[len(out.rows)] = len(out.report)
    out.report.extend(notes)
    if mode in {"unsupported", "excluded"}:
        return
    if mode in {"fixed_trigger", "immediate", "tick"}:
        out.fixed_triggers[path] = dependency
        if mode == "immediate":
            out.immediate[path] = dependency
        elif mode == "tick":
            out.tick_triggers.add(path)
        # Keep the original argument list for the Galaxy replay emitter.
        binding = events.persistent.get(path, ())
        if len(binding) == 4 and path not in scripts.worker_triggers:
            scripts.required_listeners.extend(tuple(row) for row in binding[3])
    elif mode == "factory":
        out.managed_triggers[path] = dependency
    elif mode == "absent":
        out.absent.add(path)
    elif mode == "derived":
        out.derived[path] = dependency
    elif mode == "area_alias":
        from .region_aliases import verdict
        verdict(path, scripts.static_refs[path], out.report)
    elif mode == "identity":
        out.bindings[t] = scripts.identities[t]
    elif mode == "private_shape":
        out.geometries[path] = dependency
    elif mode in {"region", "mixed_shape", "placed", "argument", "dynamic"}:
        out.bindings[t] = scripts.region_ids
        if mode == "mixed_shape":
            out.geometries[path] = dependency
        elif mode == "placed":
            out.placed_fields.add(path)
        elif mode == "argument":
            out.region_args[path] = regions.sources[path][1]
        elif mode == "dynamic":
            out.dynamic_regions.add(path)
    elif mode in {"live_value", "builder_value"}:
        out.live_fields[path] = t
        if mode == "builder_value":
            out.report.append(window(path))
    elif mode == "guarded":
        out.isolated[path] = dependency
    elif mode == "builder":
        out.report.append(window(path))
    elif mode == "live":
        out.live_fields[path] = t
        if t == "Dialog":
            out.report.append(window(path, isolated=True))
    elif mode == "sentinel":
        out.empty_controls.add(path)
    elif mode == "dormant":
        out.dormant[path] = t
    elif mode == "registered":
        out.observed.add(path)
        out.report.append(registered(path, t))
    elif mode == "grid":
        out.grids.add(path)
    elif mode not in {"image", "external", "included", "vacant", "reference", "unresolved", "dispatch", "ordinary"}:
        raise ValueError(f"Unknown field disposition {mode!r} for {path}")
    storage = "int" if mode in {"sentinel", "dormant", "vacant"} else t
    out.rows.append((path, storage, loops))
