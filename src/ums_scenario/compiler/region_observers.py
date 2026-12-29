"""Use one ordered registration plan for foreground calls and rollback."""
from ..frontend.recovery_ast import call_sites, permanent_triggers
from ..native import core

EVENT = "TriggerAddEventUnitRegion"
record = core.union_record
bindings = core.region_bindings
_journal = core.region_journal


def journal(number, entries, callbacks=None):
    return _journal(int(number), entries, callbacks)


def exclusive_owner(text, positions, start, end, handler, others):
    """Prove the remaining trigger references admit replacement of its handle."""
    start = positions(start)
    end = positions(end)
    rest = "\n".join([text[:start]+";"+text[end:],*others])
    target = permanent_triggers(rest,replacement_owners=True).get(handler)
    if target and target[1:]==[[]]:
        return target[0]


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
