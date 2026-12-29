"""Join Recovery UI evidence by declaration and constructor site.

Site numbers are local to one syntax tree. Never union two maps or use a
declaration-level type as proof that every array writer is a constructor.
"""
import json

from ..native import core
from ..source import shape

def unique_effects(records):
    return {records[i][0]: list(records[i][1:]) for i in core.unique_effects(records)}


class ObjectRegistry:
    @classmethod
    def registered(cls, facts, outside):
        """Resolve only the routes visible to a registered factory.

        The extra site types are local to this registry. Publishing them
        into rawControls would bypass other codecs' ownership requirements.
        """
        from .cursor_flow import linked_widgets

        linked = linked_widgets(facts, outside)
        types, accepted = core.registered_imports(linked, outside)
        registry = cls(linked, [*linked.get("registeredEdits", ()), *types])
        registry.list_values = {name: tuple(linked["registeredLists"][i][3:])
                                for name, i in accepted}
        return registry

    def __init__(self, facts, extra_types=()):
        self._facts = facts
        self._audit = None
        self.list_values = {}
        self._native = core.WidgetRegistry(facts, extra_types)
        self.controls = self._native.controls()
        self.dialogs = self._native.dialogs()
        self.effects = unique_effects(facts.get("controlEffects", ()))

        # Shared projection and retirement consume these views via the native bridge.
        self.surfaces = unique_effects(facts.get("windowEffects", ()))
        self.broadcasts = {}
        for site in facts.get("broadcasts", ()):
            self.broadcasts.setdefault(site["name"], []).append(site)

    def _diagnostics(self, source=None):
        # Recovery summaries contain nested records. Project only the columns
        # needed for diagnostics and leave normal emission on the typed path.
        if self._audit is None or source is not None:
            payload = [self._facts.get(key, ()) for key in (
                "controlEffects", "windowEffects", "factoryOrigins", "cursorFailures",
                "widgetRetirements", "unprovenGetters")]
            self._audit = core.WidgetAudit(self._facts, json.dumps(payload, ensure_ascii=False), source)
        return self._audit

    def sequence(self, path, parent, indices, native):
        """One typed publication per step, all publishing to the same parent."""
        from .control_plan import ControlPlan
        obj = self.controls.get(path)
        if path not in self.effects or not obj or not obj.sequence(parent, list(indices), native):
            return None
        return ControlPlan.from_effects(path, native, self.effects[path])

    def anchor_types(self, facts, projected, raw, supported):
        """Recover a declared type only after every layout borrower has a codec.

        The live allocator admits borrowed controls bottom-up. Keep their
        types scoped to the same projected family, never to unrelated claims.
        """
        return self._native.anchor_types(projected, raw, supported).items()

    def private_family(self, parent, members, claimed_sites=(), *, publications=None):
        """Prove exclusive publication, including anonymous cursor children."""
        return self._native.private(shape(parent), [shape(c) for c in members],
                                    set(claimed_sites), publications or {})

    def broadcast_owner(self, name, owner, kind, startup, excluded, *, derived=False):
        """Join a loop publication with a named scalar window in the same factory."""
        return self._native.broadcast_owner(name, owner, kind, startup, excluded, derived)

    def describe(self, kind, path):
        return json.loads(self._diagnostics().describe(self._native, kind, shape(path)))


def remember_private(state, path, facts, registry=None, source=None):
    """Freeze small summaries before instrumenting a private include.

    A constructor later routed through a registry wrapper is no longer
    visible as an SDK call. Keep the original site numbers file-local.
    This diagnostic snapshot must never grant a runtime capability.
    """
    registry = registry or ObjectRegistry(facts)
    audit = registry._diagnostics(source)
    for role, name in audit.private_names(registry._native, state.private_include_names):
        state.source_evidence[role,name] = dict(registry.describe(role,name), source=str(path))


def describe_partial(source, report, evidence=None, external=(), *, cursor_tree=None):
    """Report AST evidence separately from bank and packed verification."""
    from ..frontend.recovery_ast import index

    pending = [row.split("\t",3) for row in report if row.startswith(
        ("Partial\tControl\t", "Partial\tDialog\t"))]
    if not pending:
        return
    registry = None
    for _, kind, path, _ in pending:
        data = (evidence or {}).get((kind, shape(path)))
        if data is None:
            if registry is None:
                tree = cursor_tree or index(source)
                from .cursor_flow import linked_widgets
                registry = (ObjectRegistry(linked_widgets(tree["widgets"], external))
                            if not tree["errors"] and tree.get("widgets") else False)
                if registry:
                    registry._diagnostics(source)
            if not registry:
                continue
            data = registry.describe(kind, path)
        report.append(f"ObjectEvidence50\t{kind}\t{path}\t"+json.dumps(
            data, sort_keys=True, ensure_ascii=False, separators=(",",":")))
