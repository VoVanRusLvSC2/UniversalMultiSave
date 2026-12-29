"""Fold proven group-wide UI references into one per-player property record."""
from ..native import core

from ..frontend.recovery_ast import index
from ..presentation import binding_key
from ..templates import galaxy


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
    uses = dict(tree.get("sharedUses", ()))
    widgets = tree["widgets"]
    from ..analysis.object_registry import ObjectRegistry
    registry = ObjectRegistry(widgets)
    controls, windows = registry.effects, registry.surfaces
    for name, info in project(source, shared, rows, report, recipes, excluded):
        path = name if info.get("single") else name + "[i0]"
        if path in recipes.hosts or info.get("single"):
            dimensions[path] = 1
        parent = info["parent"]
        parent_path = parent if parent in recipes else parent+"[i0]"
        if path not in shared or (parent and parent_path not in recipes):
            continue
        key = binding_key(path, shared[path])
        ctor = info["create"]
        args = list(info["arguments"])
        # These arrays alias one stock dialog, not one dialog per player.
        # Derived hosts have a different lifetime and no authored cell mask.
        if (not parent and ctor=="DialogCreate" and path not in recipes.hosts
                and name in uses and name not in excluded
                and not core.shared_local(name)
                and set(uses[name]) <= ({"DialogSetVisible","DialogIsVisible"} |
                    ({"initialize"} if tree.get("sharedStartup") else set()))
                and all(method in {"DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen"}
                        for method,_ in info["setters"])):
            recipes.windows.add(path)
            report.append(f"SharedWindow49\tDialog\t{path}\t{dimensions[path]}")
        owner = None
        if parent:
            parent_key = binding_key(parent_path, "Dialog")
            owner = (parent_path, dimensions[parent_path], parent_path in recipes.hosts)
        body, dependency, ctor = core.shared_factory(path, shared[path], info, owner)
        if parent and parent_path not in recipes.hosts:
            recipes.owner_checks.add(path)
            # Keyboard input changes without a setter. Only native edit boxes
            # with known placement are safe for live string readback.
            if (info["create"] == "DialogControlCreate" and args == ["c_triggerControlTypeEditBox"]
                    and not info.get("before") and name in uses and parent in uses
                    and set(uses[name]) <= {"initialize", "DialogControlSetVisible", "DialogControlSetEnabled"}
                    and set(uses[parent]) <= {"initialize", "DialogIsVisible", "DialogSetVisible"}
                    and sorted(m for m, _ in info["setters"]) == ["DialogControlSetPosition", "DialogControlSetSize"]
                    and all(params[0] == "PlayerGroupAll()" for _, params in info["setters"])
                    and tree.get("sharedStartup") and path.endswith("[i0]")):
                recipes.edits.add(path)
                report.append(f"SharedEdit49\tControl\t{path}\t{parent_path}")
            # The loop publishes one label to all seats. Its text is evaluated
            # only by the author script and restored from the per-seat journal.
            if (info.get("captionStyle") and parent_path in recipes.windows
                    and info["create"] == "DialogControlCreate" and args == ["c_triggerControlTypeLabel"]
                    and not info.get("before") and path.endswith("[i0]") and name in uses
                    and set(uses[name]) <= ({"libNtve_gf_SetDialogItemText", "DialogControlSetVisible",
                                              "DialogControlSetEnabled"} |
                                             ({"initialize"} if tree.get("sharedStartup") else set()))
                    and sorted(m for m, _ in info["setters"]) == ["DialogControlSetPosition", "DialogControlSetSize"]
                    and all(params[0] == "PlayerGroupAll()" for _, params in info["setters"])):
                recipes.seat_captions.add(path)
                report.append(f"SharedSeatCaption50\tControl\t{path}\t{parent_path}")
            # A native caption has its own constructor defaults. A later
            # style or tint override would require private replacement.
            if (info["create"]=="libNtve_gf_CreateDialogItemLabel" and not info.get("before")
                    and not info["setters"] and name in uses and parent in uses
                    and set(uses[name]) <= {"initialize","DialogControlSetVisible","DialogControlSetEnabled"}
                    and set(uses[parent]) <= {"initialize","DialogIsVisible","DialogSetVisible"}
                    and tree.get("sharedStartup") and path.endswith("[i0]")):
                recipes.native_labels.add(path)
                report.append(f"SharedNativeLabel49\tControl\t{path}\t{parent_path}")
            if (info["create"] == "DialogControlCreate" and args == ["c_triggerControlTypeLabel"]
                    and name in uses and parent in uses and not info.get("before")
                    and routes.label(info, uses[name], uses[parent])):
                recipes.labels.add(path)
                report.append(f"SharedLabel49\tControl\t{path}\t{parent_path}")
            if (info["create"] == "DialogControlCreate" and args == ["c_triggerControlTypeCheckBox"]
                    and name in uses and parent in uses and not info.get("before")):
                route = routes.checkbox(name, info, uses[name], uses[parent])
                if route:
                    recipes.checkboxes.add(path)
                    report.append(f"SharedCheck49\tControl\t{path}\t{parent_path}\t{route[0]}\t{route[1]}")
            if (info["create"] in ("libNtve_gf_CreateDialogItemButton","DialogControlCreate") and name in uses
                    and parent in uses and not info.get("before")):
                route = routes.button(name, info, uses[name], uses[parent])
                if route:
                    if info["create"]=="DialogControlCreate":
                        recipes.raw_buttons.add(path)
                        report.append(f"SharedRawButton49\tControl\t{path}\t{parent_path}")
                    recipes.buttons.add(path)
                    report.append(f"SharedButton49\tControl\t{path}\t{parent_path}\t{route[0]}\t{route[1]}")
            # A scalar sibling of an alias array has a single named owner.
            # Exclude event targets, dynamic templates and all handle escapes.
            if (info.get("single") and parent_path==parent and name in controls and parent in windows
                    and not info.get("before") and not info.get("setters")
                    and not widgets.get("unknownRetirement", widgets["all"])):
                count, changes, events, escapes = windows[parent]
                makers, writes, reads, opaque, _ = controls[name]
                kind = info["create"].removeprefix("libNtve_gf_CreateDialogItem")
                if (count==1 and not events and not escapes and set(changes)<={"DialogSetVisible"}
                        and not reads and not opaque and makers==[info["create"]]
                        and ((kind=="Label" and info.get("caption") and
                              set(writes)=={"libNtve_gf_SetDialogItemText"}) or
                             (kind=="Image" and not writes))):
                    recipes.artwork[path]=kind
                    report.append(f"SharedArtwork49\tControl\t{path}\t{parent_path}\t{kind}")
            report.append(f"SharedOwnerCheck\tControl\t{path}\t{parent_path}")
        # Broadcasts may belong to a scalar window or to a parent
        # inferred from the complete sibling roster. Neither has a loop.
        derived = parent_path in recipes.hosts
        if (parent and (parent_path==parent or derived) and path.endswith("[i0]")
                and name in uses and parent not in uses and not info.get("before")
                and ctor=="UMSX_libNtve_gf_CreateDialogItemButton"
                and not widgets.get("unknownRetirement", widgets["all"])
                and not widgets.get("opaqueRetirement")
                and registry.broadcast_owner(name,parent,"c_triggerControlTypeButton",startup,excluded,
                                             derived=derived)):
            route = routes.button(name,info,uses[name],[] if derived else windows[parent][1])
            if route:
                if derived:
                    body += galaxy("SharedUIOwner").replace("@key",key).replace("@count","1").replace(
                        "@handle",f"UMSF47_Probe{parent_key}()")
                    recipes.owner_checks.add(path)
                    report.append(f"SharedOwnerCheck\tControl\t{path}\t{parent_path}")
                recipes.broadcast_buttons.add(path)
                recipes.buttons.add(path)
                dependency += f' || (mask==0 && UMS_LoadInt("{parent_key}Slots47")>1)'
                report.append(f"BroadcastButton50\tControl\t{path}\t{parent_path}")
                report.append(f"SharedButton49\tControl\t{path}\t{parent_path}\t{route[0]}\t{route[1]}")
        if info.get("caption"):
            body += galaxy("SharedUICaption").replace("@key", key)
            dependency += f" || (mask>0 && !UMSF47_Caption{key}())"
            report.append(f"SharedCaption\tControl\t{path}\tPer-seat journal")
        before = info.get("before", [])
        if before:
            labels = "".join(galaxy("SharedUILabel").replace("@args", ",".join(args)) for args in before)
            body += galaxy("SharedUILabels").replace("@key", key).replace("@labels", labels.rstrip())
            report.append(f"SharedLabels\tControl\t{path}\t{len(before)}")
        if path in recipes.hosts:
            probe, dependency = recipes.hosts[path]
            body = probe + body
        recipes[path] = (body, dependency, len(before))
        for i, line in enumerate(report):
            if line.startswith(f"SharedUI\t{shared[path]}\t{path}\t"):
                report[i] = line.replace("Requires live handle.", "Static constructor available.")
        report.append(f"SharedFactory\t{shared[path]}\t{path}\t{parent or '-'}\t{ctor}")
    core.shared_retirements(routes, tree, recipes, registry, source,
                            (set(startup), set(excluded)), report)
    return recipes


def transfer(path, kind, loops, action, track, factories=None):
    width = int(loops[0][1]) if loops else None
    return core.shared_transfer(path, kind, width, action, track, factories)


window_validator = core.shared_window
