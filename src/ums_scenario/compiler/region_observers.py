"""Use one ordered registration plan for foreground calls and rollback."""
import json
from ..frontend.recovery_ast import _query, call_sites, index, permanent_triggers
from ..native import core

EVENT = "TriggerAddEventUnitRegion"
record = core.union_record
bindings = core.region_bindings
_journal = core.region_journal


def journal(number, entries, callbacks=None):
    return _journal(int(number), entries, callbacks)


def discover(state, sources, readers):
    """Bridge the cached syntax tree to the native listener ownership pass."""
    def shapes(source):
        tree = index(source)
        return () if tree["errors"] else list(map(tuple, tree.get("privateShapes", ())))

    def registrations(name, text, *args):
        rows = json.loads(_query(name, text, *map(json.dumps, args)))
        return list(map(tuple, rows))

    core.discover_listeners(
        state, sources, shapes, readers, registrations,
        lambda text: permanent_triggers(text, replacement_owners=True),
    )


def observe(runtime, libraries, scripts):
    if not scripts.region_batches and not scripts.union_candidates:
        return runtime
    paths = [None, *libraries]
    numbers, unions, changes = core.observe_regions(
        [runtime, *libraries.values()], scripts, call_sites
    )
    scripts.observed_batches.update(numbers)
    for area in unions:
        scripts.union_events[area] = scripts.union_candidates[area]
    for index, code in changes:
        if index:
            libraries[paths[index]] = code
        else:
            runtime = code
    return runtime
