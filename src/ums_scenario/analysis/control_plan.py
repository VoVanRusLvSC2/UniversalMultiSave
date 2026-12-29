"""Shared, fail-closed property and event checks for stock UI rollback.

A plan is scoped to one allocation route. Runtime sampling can cover missing
baselines only when that route also emits and verifies the matching codec.
"""
from dataclasses import dataclass

from ..native import core


@dataclass(frozen=True)
class ControlPlan:
    path: str
    native: str
    makers: tuple
    writes: frozenset
    events: frozenset
    escapes: frozenset
    baseline: frozenset

    @classmethod
    def from_effects(cls, path, native, effects):
        makers, writes, events, escapes, baseline = effects
        return cls(path, native, tuple(makers), frozenset(writes), frozenset(events),
                   frozenset(escapes), frozenset(baseline))

    @property
    def kind(self):
        return self.native.removeprefix("c_triggerControlType")

    def routable(self, routes):
        return (len(self.makers)==1 and not self.escapes and
                all((self.path, fn) in routes for fn in self.events))

    def operations(self):
        return covered_operations(self.kind, list(self.makers), self.baseline)

    def missing(self, operations):
        return self.writes.difference(operations)

    def writable_sample_bits(self):
        """Upper bound for validating masks in the packed script report."""
        return core.sample_bits(self.kind, self.makers, self.writes, None)

    def sample_mask(self, operations):
        """A missing property invalidates the entire readback plan."""
        return core.sample_bits(self.kind, self.makers, self.writes, operations)


def registered_operations(kind, writes, baseline, allowed):
    if allowed is not covered_operations:
        raise ValueError("Registered controls require the shared property catalog")
    return core.registered_operations(kind, writes, baseline)


covered_operations = core.control_operations
METER_RANGE = frozenset(core.METER_RANGE)
METER_SETUP = frozenset(core.METER_SETUP)
METER_ALLOWED = frozenset(core.METER_ALLOWED)


def seat_meter(makers, writes, events, escapes=()):
    return core.meter_contract("seat", makers, writes, bool(events), bool(escapes), ())


def _meter(profile, plan):
    return plan.kind == "ProgressBar" and core.meter_contract(
        profile, plan.makers, plan.writes, bool(plan.events), bool(plan.escapes), plan.baseline)


def retained_meter(plan):
    return _meter("retained", plan)


def projected_meter(plan):
    return "[" not in plan.path and _meter("projected", plan)
