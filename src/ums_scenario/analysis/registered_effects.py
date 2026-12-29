"""Adapt include evidence to the native field and event planner."""
import json

from ..native import core
from .control_plan import covered_operations


def _journal(labels, selected, publication=0, placement=None, writers=None):
    """Preserve the UMS report's ASCII escaping and order of named lookups."""
    def encode(data):
        return json.dumps(data, ensure_ascii=True, separators=(",", ":"))
    return (encode(labels), selected, publication, encode(placement) if placement else None,
            encode(writers) if writers else None)


def isolated_effects(facts, others, clicks=None, *, remember=None, worker=False):
    from .object_registry import ObjectRegistry
    outside = "\n".join(others)
    registry = ObjectRegistry.registered(facts, outside)
    if remember is not None:
        remember(registry)
    lists = {name: _journal(*row) for name, row in registry.list_values.items()}
    claims = core.control_claims(registry._native, facts, registry.effects, lists, outside,
                                 set(clicks) if clicks is not None else None, worker)
    if clicks is not None:
        clicks.update((name, proof) for name, _, proof in claims if proof is not None)
    return {name: origin for name, origin, _ in claims}


def worker_profiles(facts, others):
    """Reuse the ordinary typed registry only for closed private transfers."""
    if not facts.get("workerEffects"):
        return {}
    selected, types = core.worker_imports(facts)
    if not selected:
        return {}
    records = [facts["workerEffects"][i] for i in selected]
    extra = [*facts.get("registeredEdits", ()), *types]
    return isolated_effects(dict(facts, controlEffects=records, registeredEdits=extra),
                            others, worker=True)


def registered_profiles(rows, scripts, scalar, rebuild, positioned, allowed, triggers=None,
                        report=None, *, loop_children=None, samples=None):
    """Attach the complete proof only once its field, factory and listeners agree."""
    if allowed is not covered_operations:
        raise ValueError("Registered controls require the shared property catalog")
    paths = [path for path, role, _ in rows if role == "Control" and path in positioned]
    if not paths:
        return {}
    profiles = {}
    for path, profile, mask, evidence in core.registered_profiles(
            paths, scripts.registered_effects, getattr(scripts, "registered_clicks", {}),
            scalar, rebuild, loop_children or {}, triggers or {}, report is not None,
            samples is not None):
        profiles[path] = profile
        if mask:
            samples[path] = mask
        if evidence:
            report.extend(evidence)
    return profiles


def isolated_windows(facts, others, equivalent=None):
    return dict(core.isolated_windows(facts, "\n".join(others), equivalent or {}))
