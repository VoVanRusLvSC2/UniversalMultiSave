"""Persistent keys for placed regions and immutable startup bindings."""
from ..frontend.recovery_ast import _analysis
from ..native import core


pending_verdicts = core.pending_verdicts


def placed_manifest(folder):
    """Read each editor component once, preserving UMS12 tuple identities."""
    return tuple(map(tuple, core.placed_manifest(folder)))


def placed_regions(folder):
    return tuple(core.placed_regions(folder)[0])


def placed_region_names(folder, ids):
    if not ids:
        return ()
    actual, names = core.placed_regions(folder)
    return tuple(names) if tuple(actual) == ids else ()


def placed_points(folder, tag="ObjectPoint"):
    return tuple(core.placed_points(folder, tag))


region_codes = core.region_codes
region_address = core.region_address


def _region_keys(ids, startup=()):
    return core.region_code(ids, startup, "keys")


def region_runtime(ids, startup=()):
    return core.region_code(ids, startup, "waits")


def field_regions(ids, startup=()):
    return core.region_code(ids, startup, "fields")


def local_shapes(declarations, initial, actions, data, readers=None, shape_inputs=None):
    """Prove geometry-only use before dropping a live region reference."""
    names = [name for kind, name in data if kind == "region" and name.isidentifier()]
    if not names:
        return {}
    return core.local_shapes(_analysis(), (declarations, initial, actions), names,
                             shape_inputs or {}, None if readers is None else set(readers))


def region_diagnostics(path, source, tree, ids, names):
    return core.region_diagnostics(str(path), tree, list(ids), list(names))


def startup_event_diagnostics(path, source, tree):
    return core.startup_event_diagnostics(str(path), source, tree, _analysis())


def region_motion_ids(sources, ids):
    if not ids:
        return ()
    return tuple(core.region_motion_ids(list(sources), list(ids), _analysis()))


motion_runtime = core.motion_runtime


def field_shapes(lines, geometries, area_slots, scripts):
    """Emit the shared shape primitives once and a lookup for each qualified family."""
    lines.extend(core.region_helpers(geometries, area_slots, scripts))
