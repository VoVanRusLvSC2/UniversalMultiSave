"""Fold proven group-wide UI references into one per-player property record."""
from textwrap import indent

from ..frontend.recovery_ast import index
from ..presentation import binding_key
from ..templates import galaxy


def bindings(source, rows, scripts, excluded, report):
    if "PlayerGroupNextPlayer" not in source:
        return {}
    tree = index(source)
    if tree["errors"]:
        return {}
    seen = dict(tree["sharedUI"])
    shared = {}
    for path, kind, loops in rows:
        root = path.removesuffix("[i0]")
        if (root not in seen or root in scripts.include_names or path in excluded
                or len(loops) != 1 or kind != seen[root][0] or not str(loops[0][1]).isdigit()
                or not 2 <= int(loops[0][1]) <= 30):
            continue
        shared[path] = kind
        report.append(f"SharedUI\t{kind}\t{path}\tOne property record, slot mask and per-seat flags. "
                      f"Single group assignment at line {seen[root][1]}. Requires live handle.")
    return shared


def closed_label(setters, effects, parent_effects, startup):
    """Only stock labels with explicit all-player defaults and no escaping handle."""
    initialization = {"initialize"} if startup else set()
    if set(parent_effects) - initialization - {"DialogSetVisible"}:
        return False
    style = "libNtve_gf_SetDialogItemStyle"
    tint = "libNtve_gf_SetDialogItemColor"
    caption = "libNtve_gf_SetDialogItemText"
    methods = {name for name, _ in setters}
    required = {style, tint, caption, "DialogControlSetPosition", "DialogControlSetSize"}
    allowed = required | {"libNtve_gf_SetDialogItemTooltip", "DialogControlSetEnabled", "DialogControlSetVisible"}
    return required <= methods <= allowed and set(effects) <= (initialization | {tint, caption, "DialogControlSetVisible", "DialogControlSetEnabled"})


def checked_route(tree, name, info, effects, parent_effects):
    """A wildcard listener survives recreation because it compares the live seat alias."""
    startup = {"initialize"} if tree.get("sharedStartup") else set()
    allowed = startup | {"checkedRoute", "DialogControlSetEnabled", "DialogControlSetVisible",
                         "libNtve_gf_SetDialogItemChecked"}
    if (set(effects) - allowed or set(parent_effects) - startup - {"DialogSetVisible"}
            or sorted(method for method, _ in info["setters"]) != ["DialogControlSetPosition", "DialogControlSetSize"]):
        return
    return wildcard_route(tree, name, "Checked")


def button_route(tree, name, info, effects, parent_effects):
    startup = {"initialize"} if tree.get("sharedStartup") else set()
    allowed = {"DialogControlSetVisible", "DialogControlSetEnabled",
               "libNtve_gf_SetDialogItemText", "libNtve_gf_SetDialogItemTooltip"}
    if info["create"]=="DialogControlCreate":
        # Raw buttons have no NativeLib geometry or caption defaults.
        # Require explicit all-seat setters before resolving click routes.
        if list(info["arguments"])!=["c_triggerControlTypeButton"]:
            return None
        required={"DialogControlSetPosition","DialogControlSetSize","libNtve_gf_SetDialogItemText"}
        if {method for method,_ in info["setters"]}!=required or len(info["setters"])!=3:
            return None
        for method,args in info["setters"]:
            group=args[-1] if method=="libNtve_gf_SetDialogItemText" else args[0]
            if group!="PlayerGroupAll()":
                return None
        setters=()
    else:
        setters=info["setters"]
    if (set(parent_effects) - startup - {"DialogSetVisible", "DialogIsVisible"}
            or set(effects) - allowed - startup - {"checkedRoute"}
            or any(method not in allowed for method, _ in setters)):
        return None
    if "checkedRoute" not in effects:
        return ("-", "-")
    return wildcard_route(tree, name, "Click")


def wildcard_route(tree, name, event):
    callbacks = [fn for field, fn in tree.get("sharedChecks", ()) if field == name]
    if len(callbacks) != 1:
        return
    registrations = tree["triggers"]
    creation = [r for r in registrations if r["name"] == "TriggerCreate" and r["callback"] == callbacks[0]]
    if len(creation) != 1 or not creation[0]["handle"]:
        return
    handle = creation[0]["handle"]
    events = [r for r in registrations if r["handle"] == handle and r != creation[0]]
    if (len(events) == 1 and events[0]["name"] == "TriggerAddEventDialogControl"
            and events[0]["owner"] == creation[0]["owner"] >= 0
            and events[0]["args"] == [handle, "c_playerAny", "c_invalidDialogControlId", "c_triggerControlEventType"+event]):
        return callbacks[0], handle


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
    fields = {path: (kind, loops) for path, kind, loops in rows}
    for name, info in entries:
        if info["parent"].startswith("#"):
            continue
        if not name.startswith("#"):
            yield name, info
            continue
        members = [(n, v) for n, v in entries if v["parent"] == name]
        named = info.get("field")
        host = named or "umsHost47" + binding_key(name[1:]+"[i0]", "Control")
        path = host if named else host+"[i0]"
        if host in excluded or not members or (not named and host in source):
            continue
        if named and (host not in fields or fields[host][0] != "Dialog" or fields[host][1]):
            continue
        probes, flags, children = [], [], []
        for n, v in members:
            field = n if v.get("single") else n+"[i0]"
            if v.get("single"):
                if n in excluded or n not in fields or fields[n][0] != "Control" or fields[n][1]:
                    break
            elif shared.get(field) != "Control":
                break
            count = fields[field][1][0][1] if fields[field][1] else 1
            probes.append(galaxy("SharedUIProbeChild").replace("@count", str(count))
                          .replace("@child", field.replace("[i0]", "[slot]")))
            flags.append(f'UMS_LoadInt("{binding_key(field, "Control")}Slots47")>1')
            children.append((n, dict(v, parent=host)))
        else:
            shared[path] = "Dialog"
            if named:
                report.append(f"SharedUI\tDialog\t{path}\tNamed parent")
            else:
                rows.append((path, "Dialog", [("i0", 1)]))
                report.append(f"SharedUI\tDialog\t{path}\tDerived parent")
                recipes.hosts[path] = (galaxy("SharedUIProbe").replace("@host", host)
                                        .replace("@children", "".join(probes).rstrip())
                                        .replace("@key", binding_key(path, "Dialog")),
                                        " || ((mask>0)!=(" + " || ".join(flags) + "))")
            yield host, info
            for n, v in children:
                if v.get("single"):
                    shared[n] = "Control"
                    report.append(f"SharedUI\tControl\t{n}\tSingle sibling")
                yield n, v


def fixed_list(info, effects):
    """Count immutable constructor rows. Selection can change without a script write."""
    if info["create"] != "DialogControlCreate" or info["arguments"] not in (
            ["c_triggerControlTypePulldown"], ["c_triggerControlTypeListBox"]):
        return None
    if set(effects) - {"DialogControlGetSelectedItem", "DialogControlSelectItem",
                       "DialogControlSetVisible", "DialogControlSetEnabled", "initialize"}:
        return None
    rows = 0
    geometry = []
    for method, args in info["setters"]:
        if not args or args[0] != "PlayerGroupAll()":
            return None
        if method == "DialogControlAddItem":
            rows += 1
        elif method == "DialogControlSelectItem":
            if not args[1].isdigit() or not 1 <= int(args[1]) <= rows:
                return None
        else:
            geometry.append(method)
    if rows and sorted(geometry) == ["DialogControlSetPosition", "DialogControlSetSize"]:
        return info["arguments"][0], rows


# Global handles are substituted directly into the shared window validator.
WINDOW_LOCALS = {"slot","bit","key","value","issue","layout","phase","row","membership","id","empty","channel"}


def factories(source, shared, rows, report, excluded=(), startup=()):
    if not shared:
        return {}
    dimensions = {path: int(loops[0][1]) for path, _, loops in rows if path in shared}
    recipes = Families()
    tree = index(source)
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
                and name not in WINDOW_LOCALS
                and set(uses[name]) <= ({"DialogSetVisible","DialogIsVisible"} |
                    ({"initialize"} if tree.get("sharedStartup") else set()))
                and all(method in {"DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen"}
                        for method,_ in info["setters"])):
            recipes.windows.add(path)
            report.append(f"SharedWindow49\tDialog\t{path}\t{dimensions[path]}")
        scan = verify = dependency = ""
        if parent:
            parent_key = binding_key(parent_path, "Dialog")
            scan = galaxy("SharedUIParent").replace("@count", str(dimensions[parent_path])).replace("@handle", parent)
            if parent_path == parent:
                scan = scan.replace(parent+"[slot]", parent)
            verify = galaxy("SharedUIVerify")
            dependency = f' || (mask>0 && UMS_LoadInt("{parent_key}Slots47")<=1)'
            ctor = "UMSX_" + ctor
            args.insert(0, "owner")
        setters = []
        for method, params in info["setters"]:
            method = ("UMSX_" if parent and method != "DialogControlSelectItem" else "") + method
            setters.append(f"        {method}(id,{','.join(params)});")
        body = (galaxy("SharedUIFactory").replace("@key", key).replace("@parent", scan.rstrip())
                .replace("@verify", verify.rstrip()).replace("@setters", "\n".join(setters))
                .replace("@create", f"{ctor}({','.join(args)})"))
        if parent and parent_path not in recipes.hosts:
            handle = parent if parent_path == parent else parent+"[slot]"
            body += (galaxy("SharedUIOwner").replace("@key",key).replace("@handle",handle)
                     .replace("@count",str(dimensions[parent_path])))
            recipes.owner_checks.add(path)
            # Keyboard input changes without a setter. Only native edit boxes
            # with known placement are safe for live string readback.
            if (info["create"] == "DialogControlCreate" and args[1:] == ["c_triggerControlTypeEditBox"]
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
                    and info["create"] == "DialogControlCreate" and args[1:] == ["c_triggerControlTypeLabel"]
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
            if (info["create"] == "DialogControlCreate" and args[1:] == ["c_triggerControlTypeLabel"]
                    and name in uses and parent in uses and not info.get("before")
                    and closed_label(info["setters"], uses[name], uses[parent], tree.get("sharedStartup"))):
                recipes.labels.add(path)
                report.append(f"SharedLabel49\tControl\t{path}\t{parent_path}")
            if (info["create"] == "DialogControlCreate" and args[1:] == ["c_triggerControlTypeCheckBox"]
                    and name in uses and parent in uses and not info.get("before")):
                route = checked_route(tree, name, info, uses[name], uses[parent])
                if route:
                    recipes.checkboxes.add(path)
                    report.append(f"SharedCheck49\tControl\t{path}\t{parent_path}\t{route[0]}\t{route[1]}")
            if (info["create"] in ("libNtve_gf_CreateDialogItemButton","DialogControlCreate") and name in uses
                    and parent in uses and not info.get("before")):
                route = button_route(tree, name, info, uses[name], uses[parent])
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
            route = button_route(tree,name,info,uses[name],[] if derived else windows[parent][1])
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
    for name,info in tree["sharedFactories"]:
        path=name+"[i0]"
        callback=info.get("closedCursor")
        if path not in recipes.windows or not callback or callback not in startup:
            continue
        members={n+"[i0]" for n,v in tree["sharedFactories"] if v["parent"]==name}
        # Live ownership is checked before any writes. Refuse a partial
        # family: destroying the parent invalidates every remaining child.
        if not members <= recipes.owner_checks:
            continue
        variable="umsFuture"+binding_key(path,"Dialog")
        if variable in source or variable in excluded:
            continue
        recipes.retired[path]=variable
        report.append(f"SharedRetire49\tDialog\t{path}\t{callback}\t{len(members)}")
        # Anonymous decorations belong to the closed parent. They are replayed
        # only when that parent is recreated, never on a surviving window.
        for child, descriptor in tree["sharedFactories"]:
            field = child + "[i0]"
            if descriptor["parent"] != name or child not in uses or field not in members:
                continue
            if (descriptor.get("before") and descriptor["create"] == "DialogControlCreate"
                    and descriptor["arguments"] == ["c_triggerControlTypeCheckBox"]
                    and all(params[0] == "PlayerGroupAll()" for _, params in descriptor["setters"])):
                route = checked_route(tree, child, descriptor, uses[child], uses[name])
                if route:
                    recipes.checkboxes.add(field)
                    report.append(f"SharedCheck49\tControl\t{field}\t{path}\t{route[0]}\t{route[1]}")
            spec = fixed_list(descriptor, uses[child])
            if spec or field in recipes.checkboxes:
                # These controls are published unconditionally in the parent
                # construction block. Reject an orphaned parent in preflight.
                body, dependency, count = recipes[field]
                parent_key = binding_key(path, "Dialog")
                dependency += f' || (mask==0 && UMS_LoadInt("{parent_key}Slots47")>1)'
                recipes[field] = (body, dependency, count)
            if spec:
                recipes.lists[field] = spec
                report.append(f"SharedList50\tControl\t{field}\t{path}\t{spec[0]}\t{spec[1]}")
    from .derived_art import bind_derived
    bind_derived(tree, recipes, registry, startup, source, excluded, report)
    close_scalar_windows(tree, recipes, startup, source, excluded, report)
    return recipes


def close_scalar_windows(tree, recipes, startup, source, excluded, report):
    """Retire a named singleton only after every mixed sibling can detach."""
    for key, info in tree["sharedFactories"]:
        host = info.get("field")
        callback = info.get("closedCursor")
        if (not host or host in WINDOW_LOCALS or not info.get("single") or key != "#"+host or host not in recipes
                or not callback or callback not in startup or info["create"] != "DialogCreate"
                or any(method not in {"DialogSetVisible","DialogSetImageVisible","DialogSetFullscreen"}
                       for method, _ in info["setters"])):
            continue
        roster = [n if entry.get("single") else n+"[i0]"
                  for n, entry in tree["sharedFactories"] if entry["parent"] == key]
        members = set(roster)
        # Broadcast ownership proves a single, unescaped startup publication
        # of this host. Each scalar sibling must also have its own release.
        if (len(members) != len(roster) or not members & recipes.broadcast_buttons
                or not members <= recipes.owner_checks
                or not members <= recipes.broadcast_buttons | recipes.artwork.keys()):
            continue
        variable = "umsFuture"+binding_key(host, "Dialog")
        if variable in source or variable in excluded:
            continue
        recipes.windows.add(host)
        recipes.retired[host] = variable
        report.append(f"SharedWindow49\tDialog\t{host}\t1")
        report.append(f"SharedRetire49\tDialog\t{host}\t{callback}\t{len(members)}")
        for field in sorted(members & recipes.artwork.keys()):
            body, dependency, count = recipes[field]
            dependency += f' || (mask==0 && UMS_LoadInt("{binding_key(host,"Dialog")}Slots47")>1)'
            recipes[field] = body, dependency, count


def transfer(path, kind, loops, action, track, factories=None):
    window=bool(factories and path in factories.windows)
    if action == "Restore" and not window:
        return ""
    size = int(loops[0][1]) if loops else 1
    handle = path.removesuffix("[i0]")
    template = "" if action in ("Refresh", "Readback", "Restore") else galaxy("SharedUI" + action)
    if factories and path in factories:
        if action == "Check":
            template = galaxy("SharedUIFactoryCheck").replace("@dependency", factories[path][1])
        if action == "Prepare":
            head, tail = template.split("\n", 1)
            before = galaxy("SharedUIDecorate") if factories[path][2] else ""
            bind = galaxy("SharedUIWindow" if kind == "Dialog" else "SharedUIBind")
            if path in factories.retired:
                head+=f"\n    if (mask==0 && p>0) {{ {factories.retired[path]}=p; }}"
            if path in factories.broadcast_buttons or path in factories.artwork or path in factories.raw_buttons or path in factories.native_labels or path in factories.seat_captions or path in factories.edits or path in factories.lists:
                bind += galaxy("SharedArtworkRelease49")
            template = head + "\n" + before + bind + tail
    if window and action in ("Save","Check","Prepare","Restore"):
        phase=("Save","Check","Prepare","Restore").index(action)
        template+=f"\n    if (!UMSF49_SharedWindow@key({phase},p,mask)) {{ return; }}"
    if factories and path in factories.stock:
        if action == "Save":
            template = template.replace("@capture", "if (p>0) { UMSX_StockPosition47(p); }\n    @capture")
        elif action == "Check":
            template += galaxy("SharedLabelCheck49")
        elif action == "Readback":
            template = galaxy("SharedLabelRead49")
        if path in factories.lists:
            kind_name, count = factories.lists[path]
            if action == "Save":
                template = template.replace("@capture", f"if (p>0) {{ UMSF50_ListCapture(k,p,{kind_name}); }}\n    @capture")
            template = template.replace("UMSF49_SharedLabel(", "UMSF50_List@key(").replace("Shared label", "Shared list")
        if path in factories.artwork:
            template = template.replace("UMSF49_SharedLabel(", "UMSF49_Artwork"+factories.artwork[path]+"(")
        if path in factories.seat_captions:
            template = template.replace("UMSF49_SharedLabel(", "UMSF50_SeatCaption(")
            template = template.replace("UMSX_StockPosition47(p);", "UMSF50_CaptureSeatCaption(k,p); UMSX_StockPosition47(p);")
        if path in factories.active_captions:
            mapped = 'UMSF50_CaptionMask(UMS_LoadInt(k+"Slots47")-1,UMS_LoadInt(k+"Seats48"),@size)'
            if action == "Prepare":
                template = template.replace('mask=UMS_LoadInt(k+"Slots47")-1;', 'mask='+mapped+';')
            elif action == "Readback":
                template = template.replace('mask+1!=UMS_LoadInt(k+"Slots47")','mask!='+mapped)
            elif action == "Check":
                template = template.replace('mask>=@limit', 'mask>=@limit || '+mapped+'<0')
        if path in factories.derived_art:
            template = template.replace("UMSF49_ArtworkImage(", "UMSF50_OverlayImage(")
        if path in factories.native_labels:
            template = template.replace("UMSF49_SharedLabel(", "UMSF49_ArtworkLabel(")
        if path in factories.edits:
            template = template.replace("UMSF49_SharedLabel(", "UMSF49_SharedEdit(")
        if path in factories.buttons:
            template = template.replace("UMSF49_SharedLabel(", "UMSF49_SharedButton(").replace("Shared label", "Shared button")
        if path in factories.checkboxes:
            template = template.replace("UMSF49_SharedLabel(", "UMSF49_SharedCheck(").replace("Shared label", "Shared checkbox")
    if action == "Refresh":
        template = galaxy("RefreshUI").replace("@field", "p").replace(
            "@track", " UMSW_Track(k,p);" if track and kind == "Control" else "")
        template = indent(template, "    ")
    scan = galaxy("SharedUIScan")
    if factories and path in factories.hosts:
        assign = "" if action == "Check" else f"    {handle}[0]=p;"
        scan = galaxy("SharedUIBindHost").replace("@assign", assign) + scan
        if action == "Check":
            scan = galaxy("SharedUIBindHost").replace("@assign", "") + '    k="@key";'
    if factories and path in factories.owner_checks and action in ("Save", "Check"):
        scan += "\n" + galaxy("SharedUIOwnerCheck")
    if not loops:
        scan = scan.replace("@root[i0]", handle)
        template = template.replace("@root[i0]", handle)
    body = (scan + "\n" + template).replace(
        "@key", binding_key(path, kind)).replace("@root", handle).replace(
        "@size", str(size)).replace("@limit", str(1 << size)).replace(
        "@kind", kind).replace("@prefix", "Control" if kind == "Control" else "").replace(
        "@error", "UMS.VerifyError" if action in ("Prepare", "Readback", "Restore") else "UMS.Block").replace(
        "@capture", "if (p>0) { UMSX_Control(k,p,true); }" if kind == "Control" else "").replace(
        "@apply", "UMSX_Control(k,p,false);" if kind == "Control" else "").rstrip()
    return body.replace("return;", "return false;") if action in ("Check", "Readback") else body


def window_validator(path, width):
    template = galaxy("SharedWindow49")
    if width == 1 and not path.endswith("[i0]"):
        template = template.replace("@root[slot]", "@root")
    return (template.replace("@key", binding_key(path, "Dialog"))
            .replace("@width", str(width)).replace("@limit", str(1 << width))
            .replace("@root", path.removesuffix("[i0]")))
