"""Join Recovery UI evidence by declaration and constructor site.

Site numbers are local to one syntax tree. Never union two maps or use a
declaration-level type as proof that every array writer is a constructor.
"""
from collections import defaultdict
from dataclasses import dataclass, field

from ..source import shape


@dataclass
class ObjectEvidence:
    sites: dict[int, str] = field(default_factory=dict)
    native: dict[int, set[str]] = field(default_factory=dict)
    repeated_site: bool = False
    registrations: list[int] = field(default_factory=list)
    anchors: set[str] = field(default_factory=set)
    retirements: list = field(default_factory=list)
    unknown_write: bool = False
    destroyed: bool = False

    @property
    def kinds(self):
        return {kind for types in self.native.values() for kind in types}

    def allocation_gap(self):
        """First unresolved allocation fact, independent of the runtime verdict."""
        if self.unknown_write:
            return "unknown-write"
        if not self.sites:
            return "no-publication"
        if "?" in self.sites.values():
            return "unresolved-owner"
        return self.type_gap()

    def type_gap(self):
        """One type per writer. A separate factory can resolve the owner."""
        if not self.sites or self.unknown_write:
            return "unknown-write"
        if self.repeated_site or any(len(self.native.get(i, ())) != 1 for i in self.sites):
            return "untyped-site"
        if len(self.kinds) != 1:
            return "mixed-types"
        return ""


def unique_effects(records):
    # A summary already includes all writers. Two summaries for one field
    # are ambiguous, even if the last one appears to be safe on its own.
    groups = defaultdict(list)
    for name, *values in records:
        groups[name].append(values)
    return {name: entries[0] for name, entries in groups.items() if len(entries)==1}


class ObjectRegistry:
    @classmethod
    def registered(cls, facts, outside):
        """Resolve only the routes visible to a registered factory.

        The extra site types are local to this registry. Publishing them
        into rawControls would bypass other codecs' ownership requirements.
        """
        from .cursor_flow import linked_widgets

        linked = linked_widgets(facts, outside)
        sites = linked.get("widgetOwners", ())
        extra = list(linked.get("registeredEdits", ()))
        lists = {}
        for i, kind, symbols, labels, selected, *position in linked.get("registeredLists", ()):
            if not any(symbol in outside for symbol in symbols):
                extra.append((i, kind))
                lists[sites[i][0]] = (labels, selected, *position)
        for (i, kind, *_), symbols in linked.get("dispatchControls", ()):
            if not any(symbol in outside for symbol in symbols):
                extra.append((i, kind))
        registry = cls(linked, extra)
        registry.list_values = lists
        return registry

    def __init__(self, facts, extra_types=()):
        from .ui_candidates import unclaimed_sites
        self.candidates = unclaimed_sites(facts)
        self.cursor_failures = dict(facts.get("cursorFailures", ()))
        self.factory_origins = dict(facts.get("factoryOrigins", ()))
        self.list_values = {}
        self.controls = defaultdict(ObjectEvidence)
        self.dialogs = defaultdict(ObjectEvidence)
        self.effects = unique_effects(facts.get("controlEffects", ()))
        self.surfaces = unique_effects(facts.get("windowEffects", ()))
        self.broadcasts = defaultdict(list)
        for site in facts.get("broadcasts", ()):
            self.broadcasts[site["name"]].append(site)
        self.children = defaultdict(set)
        self.unbound = defaultdict(set)
        roles = {"Control": self.controls, "Dialog": self.dialogs}
        sites = facts.get("widgetOwners", ())
        for i, (name, role, owner) in enumerate(sites):
            if role in roles:
                roles[role][name].sites[i] = owner
            if role=="Control":
                self.children[owner].add(name)
        from itertools import chain
        for i, kind, *_ in chain(facts.get("rawControls", ()), extra_types):
            name, role, _ = sites[i]
            if role=="Control":
                obj = self.controls[name]
                if i in obj.native:
                    obj.repeated_site = True
                obj.native.setdefault(i, set()).add(kind)
        for i, anchor in facts.get("relativeControls", ()):
            self.controls[sites[i][0]].anchors.add(anchor)
        for name, role, pos in facts.get("registrations", ()):
            if role in roles:
                roles[role][name].registrations.append(pos)
        for owner, _, pos, *_ in facts.get("unboundChildren", ()):
            self.unbound[owner].add(pos)
        writes = set(facts.get("invalidWrites", ()))
        destroyed = set(facts.get("destroyed", ()))
        for table in roles.values():
            for name, obj in table.items():
                root = name.split(".",1)[0].split("[",1)[0]
                obj.unknown_write = name in writes or root in writes
                obj.destroyed = name in destroyed
        for name, *event in facts.get("widgetRetirements", ()):
            for table in roles.values():
                if name in table:
                    table[name].retirements.append(event)

    def sequence(self, path, parent, indices, native):
        """One typed publication per step, all publishing to the same parent."""
        from .control_plan import ControlPlan
        obj = self.controls.get(path)
        if (not obj or obj.allocation_gap() or obj.anchors or obj.destroyed or obj.retirements
                or obj.kinds!={native} or set(obj.sites.values())!={parent}
                or len(obj.sites)!=len(indices) or set(obj.sites)!=set(indices)
                or len(set(obj.registrations))!=len(indices) or len(obj.registrations)!=len(indices)
                or path not in self.effects):
            return None
        return ControlPlan.from_effects(path, native, self.effects[path])

    def anchor_types(self, facts, projected, raw, supported):
        """Recover a declared type only after every layout borrower has a codec.

        The live allocator admits borrowed controls bottom-up. Keep their
        types scoped to the same projected family, never to unrelated claims.
        """
        sites = facts["widgetOwners"]
        paths = {shape(path): path for path in projected}
        for site, kind, _, (borrowers, copies) in facts.get("linkedControls", ()):
            if not borrowers or copies:
                continue
            name, role, owner = sites[site]
            host = paths.get(name)
            if role != "Control" or not host or raw.get(host) != kind:
                continue
            record = self.controls[name]
            if (record.unknown_write or record.native or len(record.sites)!=1
                    or owner!=shape(projected[host]) or owner=="?"):
                continue
            for index in borrowers:
                child, role, parent = sites[index]
                path = paths.get(child)
                entry = self.controls.get(child)
                if (role!="Control" or child==name or parent!=owner or path not in supported
                        or projected.get(path)!=projected[host] or not entry
                        or entry.allocation_gap() or entry.anchors!={name}
                        or entry.kinds!={raw.get(path)} or len(entry.sites)!=1):
                    break
            else:
                yield name, {kind}

    def private_family(self, parent, members, claimed_sites=(), *, publications=None):
        """Prove exclusive publication, including anonymous cursor children."""
        key = shape(parent)
        window = self.dialogs.get(key)
        if not window or len(window.sites)!=1 or len(window.registrations)!=1:
            return False
        cursor = next(iter(window.sites.values()))
        if not cursor.startswith("#") or window.unknown_write:
            return False
        # A complete row is rebuilt atomically. Only an observed retirement
        # of its entire parent may remove all children together.
        if window.destroyed and (not publications or not window.retirements or
                any(r[0] != "DialogDestroy" for r in window.retirements)):
            return False
        expected = {shape(c) for c in members}
        if len(expected)!=len(members) or key in expected:
            return False
        for name in expected:
            child = self.controls.get(name)
            count = (publications or {}).get(name, 1)
            if not child or child.unknown_write or child.destroyed or len(child.registrations)!=count:
                return False
            if publications and (len(child.sites)!=count or not set(child.sites.values()) <= {cursor, key} or child.retirements):
                return False
        for owner in (key, cursor):
            if self.children[owner] - expected or self.unbound[owner].difference(claimed_sites):
                return False
            if any(owner in other.sites.values() for n, other in self.dialogs.items() if n!=key):
                return False
        return True

    def broadcast_owner(self, name, owner, kind, startup, excluded, *, derived=False):
        """Join a loop publication with a named scalar window in the same factory."""
        sites = self.broadcasts.get(name, ())
        if len(sites)!=1 or name in excluded or owner in excluded:
            return False
        site = sites[0]
        if site["kind"]!=kind or site["chain"][0] not in startup or set(site["chain"]) & set(excluded):
            return False
        if derived:
            # There is no global parent handle. The generated owner probe
            # must establish consensus across all siblings on every pass.
            return True
        parent = self.dialogs.get(owner)
        surface = self.surfaces.get(owner)
        if not parent or parent.unknown_write or parent.destroyed or not surface:
            return False
        count, writes, children, escapes = surface
        return (count==1 and not children and not escapes and len(parent.sites)==1
                and next(iter(parent.sites.values())).startswith("#")
                and set(writes)<={"DialogSetVisible","DialogIsVisible"})


    def describe(self, kind, path, reads=None):
        """Show the available evidence, without changing coverage classifications."""
        name = shape(path)
        if kind=="Control":
            obj = self.controls.get(name, ObjectEvidence())
            fact = self.effects.get(name)
            stage = obj.allocation_gap()
            if not stage:
                stage = "no-summary" if not fact else "escapes" if fact[3] else "typed"
        else:
            obj = self.dialogs.get(name, ObjectEvidence())
            fact = self.surfaces.get(name)
            if not fact:
                stage = "no-summary"
            elif fact[0]!=1:
                stage = "multiple-or-missing"
            elif fact[3]:
                stage = "escapes"
            else:
                stage = "child-sites" if fact[2] else "single"
        detail = {}
        if reads and (kind,name) in reads:
            detail["unclaimed_reads"] = reads[kind,name]
        if kind=="Control":
            pending = [[i,sorted(self.candidates.get(i,()))] for i in obj.sites
                       if len(obj.native.get(i, ()))!=1]
            if pending:
                detail["untyped_sites"] = pending
                origins = [dict(self.factory_origins[i], site=i) for i, _ in pending
                           if i in self.factory_origins]
                if origins:
                    detail["factory_origins"] = origins
                failures = [dict(self.cursor_failures[i], site=i) for i, _ in pending
                            if i in self.cursor_failures]
                if failures:
                    detail["cursor_failures"] = failures
            if fact:
                detail["factories"] = fact[0]
                detail["baseline"] = fact[4]
        return dict(**detail, stage=stage, origins=sorted(obj.sites.values()), kinds=sorted(obj.kinds),
                    writes=fact[1] if fact else None, escapes=fact[3] if fact else None,
                    anchors=sorted(obj.anchors), retirements=obj.retirements,
                    events=fact[2] if fact and kind=="Control" else None,
                    registrations=len(obj.registrations))


def remember_private(state, path, facts, registry=None, source=None):
    """Freeze small summaries before instrumenting a private include.

    A constructor later routed through a registry wrapper is no longer
    visible as an SDK call. Keep the original site numbers file-local.
    This diagnostic snapshot must never grant a runtime capability.
    """
    from .ui_candidates import unresolved_reads
    registry = registry or ObjectRegistry(facts)
    reads = unresolved_reads(facts, source)
    for role, objects in (("Control", registry.controls), ("Dialog", registry.dialogs)):
        # Includes can contain only a getter. Keep it even if no creator
        # qualified, but never seed the trusted object registry with it.
        for name in sorted(set(objects) | {n for k,n in reads if k==role}):
            root = name.split(".",1)[0].split("[",1)[0]
            if root in state.private_include_names:
                state.source_evidence[role,name] = dict(registry.describe(role,name,reads), source=str(path))


def describe_partial(source, report, evidence=None, external=(), *, cursor_tree=None):
    """Report AST evidence separately from bank and packed verification."""
    import json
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
                from .ui_candidates import unresolved_reads
                reads = unresolved_reads(tree.get("widgets") or {}, source)
                registry = (ObjectRegistry(linked_widgets(tree["widgets"], external))
                            if not tree["errors"] and tree.get("widgets") else False)
            if not registry:
                continue
            data = registry.describe(kind, path, reads)
        report.append(f"ObjectEvidence50\t{kind}\t{path}\t"+json.dumps(
            data, sort_keys=True, ensure_ascii=False, separators=(",",":")))
