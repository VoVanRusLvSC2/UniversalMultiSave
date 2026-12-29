"""Fold proven group-wide UI references into one per-player property record."""
from ..native import core

from ..frontend.recovery_ast import index


def bindings(source, rows, scripts, excluded, report):
    if "PlayerGroupNextPlayer" not in source:
        return {}
    tree = index(source)
    if tree["errors"]:
        return {}
    shared = {}
    for path, kind, evidence in core.shared_bindings(
            rows, tree["sharedUI"], set(scripts.include_names), set(excluded)):
        shared[path] = kind
        report.append(evidence)
    return shared


class Families(dict):
    def __init__(self):
        super().__init__()
        self.hosts = {}
        self.windows = set()
        self.retired = {}
        self.owner_checks = set()
        self.artwork = {}
        self.derived_art = {}
        self.labels = set()
        self.checkboxes = set()
        self.buttons = set()
        self.raw_buttons = set()
        self.broadcast_buttons = set()
        self.attached = {}
        self.native_labels = set()
        self.seat_captions = set()
        self.active_captions = set()
        self.edits = set()
        self.lists = {}

    @property
    def stock(self):
        return self.labels | self.checkboxes | self.buttons | self.native_labels | self.seat_captions | self.edits | set(self.lists) | set(self.artwork)


def project(source, shared, rows, report, recipes, excluded):
    entries = index(source)["sharedFactories"]
    families = core.shared_families(source, rows, entries, shared, set(excluded))
    # Apply validated families in declaration order. Keep the Recovery tree
    # immutable because other compiler passes reuse the same descriptors.
    for i, (name, info) in enumerate(entries):
        if info["parent"].startswith("#"):
            continue
        if not name.startswith("#"):
            yield name, info
            continue
        if i not in families:
            continue
        host, path, children, probe = families[i]
        shared[path] = "Dialog"
        if probe is None:
            report.append(f"SharedUI\tDialog\t{path}\tNamed parent")
        else:
            rows.append((path, "Dialog", [("i0", 1)]))
            report.append(f"SharedUI\tDialog\t{path}\tDerived parent")
            recipes.hosts[path] = probe
        yield host, info
        for child in children:
            field, descriptor = entries[child]
            if descriptor.get("single"):
                shared[field] = "Control"
                report.append(f"SharedUI\tControl\t{field}\tSingle sibling")
            yield field, dict(descriptor, parent=host)


def factories(source, shared, rows, report, excluded=(), startup=()):
    if not shared:
        return {}
    dimensions = {path: int(loops[0][1]) for path, _, loops in rows if path in shared}
    recipes = Families()
    tree = index(source)
    routes = core.SharedRoutes(tree)
    widgets = tree["widgets"]
    from ..analysis.object_registry import ObjectRegistry
    registry = ObjectRegistry(widgets)
    context = dict(uses=dict(tree.get("sharedUses", ())), startup=set(startup), excluded=set(excluded),
                   unknown=widgets.get("unknownRetirement", widgets["all"]),
                   opaque=widgets.get("opaqueRetirement"))
    for name, info in project(source, shared, rows, report, recipes, excluded):
        path = name if info.get("single") else name + "[i0]"
        if path in recipes.hosts or info.get("single"):
            dimensions[path] = 1
        parent = info["parent"]
        parent_path = parent if parent in recipes else parent+"[i0]"
        if path not in shared or (parent and parent_path not in recipes):
            continue
        width = dimensions[parent_path if parent else path]
        core.shared_construct(routes, recipes, registry, report,
                              (name, path, shared[path], parent_path, width), info, context)
    for i, line in enumerate(report):
        if line.startswith("SharedUI\t"):
            _, kind, path, _ = line.split("\t", 3)
            if path in recipes and shared[path] == kind:
                report[i] = line.replace("Requires live handle.", "Static constructor available.")
    core.shared_retirements(routes, tree, recipes, registry, source,
                            (set(startup), set(excluded)), report)
    return recipes


def transfer(path, kind, loops, action, track, factories=None):
    width = int(loops[0][1]) if loops else None
    return core.shared_transfer(path, kind, width, action, track, factories)


window_validator = core.shared_window
