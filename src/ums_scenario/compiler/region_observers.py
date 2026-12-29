"""Use one ordered registration plan for foreground calls and rollback."""
from ..frontend.recovery_ast import _analysis, index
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

    core.discover_listeners(state, sources, shapes, readers, _analysis())


def observe(runtime, libraries, scripts):
    # A previous scan may have seen a different direction, owner or include.
    # Invalidate first so even an exception cannot reuse its registration proof.
    scripts.observed_batches.clear()
    scripts.union_events.clear()
    if not scripts.region_batches and not scripts.union_candidates:
        return runtime
    paths = [None, *libraries]
    numbers, unions, changes = core.observe_regions(
        [runtime, *libraries.values()], scripts, _analysis()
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
