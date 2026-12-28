"""Adapt the native frame plan to the remaining Python worker emitter."""
from ..native import core

array_indices = core.array_indices


def wait_locals(pre, actions, reset=None, models=(), timers=(), sounds=(),
                private_group=None, borrowed=(), scalars=None, audiences=None):
    excluded = set(borrowed)
    if private_group is not None:
        excluded.add(private_group)
    plan = core.wait_locals(pre, actions, reset is not None,
                            (set(models), set(timers), set(sounds), excluded))
    declarations, variables, resets, numbers, groups = plan
    for target, values in ((reset, resets), (scalars, numbers), (audiences, groups)):
        if target is not None:
            target.extend(values)
    return declarations, variables


def shared_slots(fields, counts, actions, sleep_lines, count, required=None):
    plan = core.shared_slots(fields, list(counts.items()), actions, sleep_lines, count,
                             {pc: set(names) for pc, names in (required or {}).items()})
    if plan is None:
        return fields, counts, {}
    variables, sizes, active = plan
    return variables, dict(sizes), active


class FrameStores:
    def __init__(self, owner, counts, steps):
        self._stores = core.FrameStores(owner, list(counts.items()), steps)
        self.helpers = self._stores.helpers

    def writes(self, values):
        return self._stores.writes(list(values.items()))
