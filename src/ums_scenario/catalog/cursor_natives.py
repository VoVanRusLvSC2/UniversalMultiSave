"""Read the same cursor evidence as the Rust Recovery prelude."""
import json

from ..native import core as backend

# The SDK extraction tool needs the reviewed dependencies as input.
_rules = json.loads(backend.SDK_RULES)
_BODIES = _rules["reviewed_bodies"]
_SIGNATURES = _rules["reviewed_signatures"]


def _lookup(group, catalog, core):
    raw = backend.sdk_evidence(group, json.dumps(core), json.dumps(catalog))
    return json.loads(raw)


def trigger_subscriptions(catalog, core):
    yield from _lookup("trigger_subscriptions", catalog, core)


def cursor_native_arities(catalog, core):
    return _lookup("cursor_native", catalog, core)


def cursor_helpers(core):
    return _lookup("cursor_helpers", {}, core)


def startup_actions(catalog, core):
    for name, count in _lookup("startup_actions", catalog, core):
        yield name, count


def cursor_factories(catalog, core):
    return [(name, args) for name, args in _lookup("cursor_factories", catalog, core)]


def swarm_cursor_actions(catalog, core):
    return _lookup("swarm_cursor_actions", catalog, core)
