"""Compatibility API for per-signature audits of Rust dialog rules.

Only requests the symbols used by a particular proof. This also allows
instrumented SDK readers to trace the exact dependencies of each query.
"""
import json

from ..native import core as backend

_REQUIREMENTS = json.loads(backend.SDK_RULES)["arities"]


def _lookup(group, core):
    symbols = {name: core.get(name) for name in _REQUIREMENTS[group]}
    return json.loads(backend.sdk_evidence(group, json.dumps(symbols), "{}", "{}"))


def owner_arities(core):
    return _lookup("owner", core)


def handoff_read_arities(core):
    return _lookup("handoff_read", core)


def control_argument_arities(core):
    return _lookup("control_argument", core)


def control_tail_arities(core):
    return _lookup("control_tail", core)


def dimension_arities(core):
    return _lookup("dimension", core)


def unit_tail_arities(core):
    return _lookup("unit_tail", core)


def dispatch_tail_arities(core):
    return _lookup("dispatch_tail", core)


def flow_arities(core):
    return _lookup("flow", core)
