"""Certify a field only if every observed use has a rollback strategy."""
from ..frontend.recovery_ast import index
from ..source import shape
from ..native import core

from ..analysis.cursor_flow import linked_widgets
from ..analysis.control_plan import ControlPlan, covered_operations, retained_meter


def verified_routes(report, *, projected_only=False):
    return core.verified_routes(report, projected_only)


def unresolved_uses(graph, path, escapes):
    return core.unresolved_uses(graph.delayed_clicks, path, list(escapes))


def describe(source, report, graph, raw, displaced, includes, panels=None, *, cursor_tree=None):
    if not graph.edges:
        return
    widgets = linked_widgets((cursor_tree or index(source))["widgets"], includes)
    graph.bind_layout(widgets)
    from ..compiler.layout_groups import candidates, bind
    groups = candidates(widgets, graph, displaced, includes)
    if groups:
        # A parent or a child may still fail its property/event audit. Test
        # the complete group before publishing any of its dependencies.
        from copy import deepcopy
        trial = deepcopy(graph)
        for host, items in groups.items():
            trial.anchors.update({item:{host} for item in items})
        _project(widgets, report.copy(), trial, raw, displaced, includes, panels)
        groups = {host:items for host,items in groups.items()
                  if all(name in trial.profiles for name in (*items,host))}
        for host, items in groups.items():
            graph.anchors.update({item:{host} for item in items})
    _project(widgets, report, graph, raw, displaced, includes, panels)
    bind(groups, graph, report)


def _project(widgets, report, graph, raw, displaced, includes, panels):
    """Apply the native plan to either a private layout trial or the final graph."""
    replacements, details, samples, hosts, anchors, profiles = core.project_controls(
        widgets, report, graph, raw, displaced, includes, panels or {})
    for index, row in replacements:
        report[index] = row
    report.extend(details)
    graph.samples.update(samples)
    graph.panel_routes.update(hosts)
    graph.named_anchors.update(anchors)
    graph.profiles.update(profiles)


def built_controls(source, report, graph, raw, children, includes, staged=None, triggers=None, rows=(), ui_excluded=(), retained=None, scroll=None, cursor_tree=None):
    """Reuse the stock journal for children allocated inside a parent builder.

    A scalar child uses a Child tag. Projected cells use the Raw48 codec and
    reuse any ID published by the builder before attempting native creation.
    """
    guarded={r.split("\t")[2] for r in report if r.startswith("CursorGuard49\t")}
    startup = {r.split("\t")[2] for r in report if r.startswith("CursorStartup49\t")}
    routes = verified_routes(report)
    # Both families use the checked raw slot codec. For a split child
    # PrepareRaw constructs the item after the window factory. A projected
    # child reuses the handle created inside that same factory.
    projected = {r[2]:r[3] for r in (line.split("\t") for line in report)
                 if r[0] in {"ProjectedChild48", "SplitChild48"}}
    if not children and not projected:
        return
    facts = linked_widgets((cursor_tree or index(source))["widgets"], includes,
                           guarded={shape(path) for path in guarded if path in projected and path in raw})
    from ..analysis.object_registry import ObjectRegistry
    registry = ObjectRegistry(facts)
    uses = registry.effects.copy()
    kinds = {name: obj.kinds for name, obj in registry.controls.items() if obj.native}
    supported = {r.split("\t")[2] for r in report if r.startswith("Supported\tControl\t")}
    kinds.update(registry.anchor_types(facts, projected, raw, supported))
    # Split children and owner-graph children share the Raw48 codec. A
    # selection must be checked against the actual parent in both paths.
    peers = {}
    selection_rows = facts.get("selectionEffects", ())
    selections = (core.selection_bindings(facts, graph.selection_sources, includes)
                  if selection_rows and projected else {})
    for path in projected:
        key = shape(path)
        if key in uses or key not in selections or path in guarded or path in ui_excluded:
            continue
        targets, row = selections[key]
        fact = tuple(selection_rows[row][1][1:])
        native = "c_triggerControlType"+fact[0][0].removeprefix("libNtve_gf_CreateDialogItem")
        if native!=raw.get(path) or kinds.get(key, {native})!={native}:
            continue
        peers[path] = tuple(targets)
        uses[key], kinds[key] = fact, {native}
    # Only private, compiler-published variables have a complete alias
    # inventory. Ordinary fields still require the generic effects pass.
    scroll = {name: proof for name,proof in (scroll or {}).items()
              if name not in uses and name not in kinds and name not in guarded
              and name not in projected and name not in ui_excluded}
    for name in scroll:
        kinds[name] = {"c_triggerControlTypeLabel"}
        uses[name] = (["libNtve_gf_CreateDialogItemLabel"], ["DialogControlSetPosition"], [], [], [])
    from ..analysis.list_plan import builder_lists
    lists = builder_lists(facts, uses, children, includes)
    for field, (native, *_) in lists.items():
        kinds.setdefault(field, {native})
    from .staged_children import staged_children, pending_slots
    pending_slots(source, facts, report)
    branches = set()
    for entry in report:
        if not entry.startswith("BranchOwner49\t"):
            continue
        _, _, child, parent, helper, count, maker, effects = entry.split("\t")
        key = shape(child)
        if child not in raw or projected.get(child)!=parent or key in uses or key in kinds:
            continue
        branches.add(child)
        kinds[key] = {raw[child]}
        uses[key] = ([maker], effects.split(","), [], [], [])
    single = {r.split("\t")[2] for r in report if r.startswith("DialogLifetime\tDialog\t")
              and r.endswith("Private constructor, 1 children, explicit absence")}
    staged_routes = staged_children(facts, children, staged, triggers, uses, kinds)
    # Resolve scalar hosts first. Both the preset projection and the original
    # cursor analysis must identify the same, independently proven sibling.
    hosts = dict(facts.get("placementHosts", ()))
    # An anchor may have a separate click or selection protocol. Only its
    # typed allocation, matching dimensions and placement are dependencies.
    axes = {path:dims for path,_,dims in rows if dims and path in projected and path in raw
            and path not in ui_excluded and path.split("[")[0].split(".")[0] not in includes}
    fields = {shape(path):path for path in axes}
    grids = {}
    for member, host in facts.get("gridAnchors", ()):
        item, sibling = fields.get(member), fields.get(host)
        if (item and sibling and item!=sibling and axes[item]==axes[sibling] and
                projected[item]==projected[sibling] and host not in dict(facts["gridAnchors"]) and
                raw[sibling]=="c_triggerControlTypeButton"):
            grids[item] = sibling
    links = {}
    for row in report:
        if row.startswith("WindowPreset\t"):
            _, owner, _, _, pairs = row.split("\t")
            for pair in pairs.split(","):
                if ">" in pair:
                    child, target = pair.split(">")
                    links[child] = (owner, target)
    ordered = sorted(enumerate(report.copy()), key=lambda pair: len(pair[1].split("\t"))>2 and
                     pair[1].split("\t")[2] in links)
    for i, line in ordered:
        parts = line.split("\t", 3)
        if parts[:2] != ["Partial", "Control"]:
            continue
        path = parts[2]
        if path in guarded and parts[3].startswith("Stock decoration with separate window"):
            continue
        if path in guarded:
            report[i]=f"Partial\tControl\t{path}\tTyped child with runtime parent check. External call may change dialog cursor."
        if path in projected and path in raw:
            parent, codec = projected[path], "Raw48"
        elif path in children and parts[3].startswith("Recreate under "):
            parent, codec = children[path][0], "Child"
        else:
            continue
        name = shape(path)
        if (codec=="Raw48" and name in uses and len(kinds.get(name, ()))>1 and
                path not in guarded and path not in branches and path not in ui_excluded and
                not any(ref.split("[")[0].split(".")[0] in includes for ref in (path,parent))):
            from .mixed_controls import bind
            if bind(facts,path,parent,raw[path],uses[name],report,graph,routes):
                report[i] = (f"Supported\tControl\t{path}\tBuilder stock control. Per-slot type, "
                             "property journal, placement and event routes checked. Fade interpolation approximate.")
            continue
        if name not in uses or len(kinds.get(name, ())) != 1:
            continue
        if any(ref.split("[")[0].split(".")[0] in includes for ref in (path, parent)):
            continue
        native, = kinds[name]
        if codec == "Raw48" and raw[path] != native:
            continue
        kind = native.removeprefix("c_triggerControlType")
        makers, writes, events, escapes, baseline = uses[name]
        escapes = unresolved_uses(graph, path, escapes)
        checkbox = kind == "CheckBox" and makers == ["libNtve_gf_CreateDialogItemCheckBox"]
        plan = ControlPlan.from_effects(path, native, (makers, writes, events, escapes, baseline))
        archived = (parent in (retained or {}) and path in retained[parent][2] and
                    path not in guarded and path not in staged_routes and codec=="Child" and retained_meter(plan))
        from ..analysis.control_plan import projected_meter
        split_meter = (codec=="Raw48" and path not in guarded and path not in staged_routes
                       and path not in branches and projected_meter(plan))
        progress = archived or split_meter or (kind=="ProgressBar" and codec=="Child" and makers==["DialogControlCreate"]
                    and not events and path not in staged_routes and parent in single
                    and {"DialogControlSetPosition","DialogControlSetSize"} <= set(writes))
        journal = (codec=="Child" and path in lists and native==lists[path][0]
                   and path not in guarded and path not in staged_routes)
        if (not checkbox and not progress and not journal and kind not in {"Label", "Button", "Image"}) or escapes or len(makers)!=1:
            continue
        if not plan.routable(routes):
            continue
        allowed = plan.operations()
        if archived or journal:
            allowed.update(plan.writes)
        # A delay between allocation and style can leave an inherited value.
        # Only a single unaliased child can be replaced without affecting z-order.
        reset = (codec=="Child" and parent in single and not events and path in staged_routes
                 and makers==["libNtve_gf_CreateDialogItemLabel"]
                 and set(writes) <= {"libNtve_gf_SetDialogItemText","libNtve_gf_SetDialogItemStyle",
                                     "libNtve_gf_SetDialogItemColor","DialogControlFadeTransparency"}
                 and bool(set(writes)-allowed))
        if reset:
            allowed.update({"libNtve_gf_SetDialogItemStyle","libNtve_gf_SetDialogItemColor"})
        if "DialogControlSetPositionRelative" in writes:
            owner, target = links.get(path, (None, None))
            if codec=="Raw48" and path in grids and kind=="Image" and set(writes)<={
                    "DialogControlSetPositionRelative","DialogControlSetVisible","DialogControlSetEnabled",
                    "libNtve_gf_SetDialogItemImage","libNtve_gf_SetDialogItemDesaturated"}:
                target = grids[path]
            elif (codec != "Child" or owner != parent or hosts.get(name) != [target]
                    or target not in graph.built or graph.built[target][1:] != (parent, "Child")
                    or target in graph.builder_anchors):
                continue
            allowed.add("DialogControlSetPositionRelative")
        # A projected builder child uses the same keyed Raw48 record as
        # an independent allocation. Child-only and displaced slots do not.
        sample = 0
        if (codec == "Raw48" and path not in guarded and path not in branches
                and path not in staged_routes and path not in ui_excluded):
            sample = plan.sample_mask(allowed)
        if plan.missing(allowed) and not sample:
            continue
        if checkbox and any(not any(r.startswith(f"ChildChecked49\tControl\t{path}\t") and
                                     r.split("\t")[4]==fn for r in report) for fn in events):
            continue
        if "DialogControlSetPositionRelative" in writes:
            if codec=="Raw48":
                graph.grid_anchors[path] = target
            else:
                graph.builder_anchors[path] = target
            report.append(f"BuilderAnchor49\tControl\t{path}\t{target}")
        if checkbox:
            report.append(f"BuilderCheckbox49\tControl\t{path}\t{makers[0]}")
        if reset:
            graph.inherited_labels.add(path)
            report.append(f"StagedInheritance49\tControl\t{path}\t{parent}")
        if path in staged_routes:
            report.append("\t".join(("StagedChild49","Control",path,*staged_routes[path])))
            if makers==["DialogControlCreate"]:
                positions = [args for child,*args in facts["stagedPositions"] if child==path]
                if positions:
                    position, = positions
                    report.append("\t".join(("StagedPosition49","Control",path,*position)))
                else:
                    report.append(f"StagedDefault49\tControl\t{path}\t{parent}")
                    for child,*args in facts.get("priorPositions", ()):
                        if child==path:
                            report.append("\t".join(("PriorPosition49","Control",path,*args)))
        if journal:
            graph.builder_lists[path] = lists[path]
            _, offset, selected, labels, *placement = lists[path]
            from ..analysis.list_plan import write_list_proof
            if placement:
                write_list_proof(report, path, *placement)
            report.append(f"BuilderRows50\tControl\t{path}\t{selected}\t{labels}\t{offset}")
        if sample:
            graph.samples[path] = sample
            report.append(f"StockSample49\tControl\t{path}\t{kind}\t{sample}")
        graph.built[path] = native, parent, codec
        for peer in peers.get(path, ()):
            report.append(f"SelectionUse50\tControl\t{peer}\t{path}\t{parent}")
        if path in scroll:
            graph.scroll_labels[path] = scroll[path]
            report.append("\t".join(("ScrollFrame50",path,*map(str,scroll[path]))))
        for fn in sorted(events):
            report.append(f"BuilderEvent49\tControl\t{path}\t{fn}")
        report.append("\t".join(("BuilderControl49","Control",path,parent,native,codec,",".join(writes) or "constructor")))
        closed = path in startup and path in guarded and codec=="Raw48"
        status="Partial" if (path in guarded and not closed) or path in branches else "Supported"
        caveat=" External call may change dialog cursor." if path in guarded else ""
        if closed:
            caveat=" Startup-only dialog creators. Registered parent checked at capture, preflight and restore."
        if path in branches:
            caveat=" Relative drawing order of factory siblings is unverified."
        report[i] = (f"{status}\tControl\t{path}\tBuilder stock control. Parent, presence, type, placement "
                     "and seat journal checked. Localized text presence only. Fade interpolation approximate."+caveat)
        if archived:
            report.append(f"RefreshMeter50\tControl\t{path}\t{parent}")
            report[i] = f"Partial\tControl\t{path}\tMeter properties checked. Generation history pending."
        if path in staged_routes:
            report[i] += " Staged worker verified."
