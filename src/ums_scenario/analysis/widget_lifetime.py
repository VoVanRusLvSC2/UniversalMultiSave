"""Register UI identities in editable includes, using Recovery call spans."""

from ..frontend.recovery_ast import index
from ..native import core


def helper_diagnostics(path, source, tree, captured=()):
    """Report source evidence independently of runtime ownership and replay."""
    if tree["errors"] or not tree.get("widgets"):
        return ""
    return core.helper_diagnostics(str(path), source, tree["widgets"], set(captured))


def suspended_dialogs(tree, source, filename):
    """Report source-order dependencies, without claiming a path is reachable."""
    return core.suspended_dialogs(tree, source, str(filename))


def observe_widgets(exported, files, state):
    # A local script can supply every registration and deletion for its own
    # controls. If another file can destroy those handles, decline the proof.
    # Clearing one dialog invalidates its child generations only. Destroying
    # every dialog would also remove the private UMS windows.
    destroy = {"DialogDestroy", "DialogControlDestroy", "DialogControlDestroyAll"}
    destructive = destroy | {"DialogDestroyAll"}
    origins = []
    for path, source in [(None, exported), *files.items()]:
        if not any(fn in source for fn in destructive):
            continue
        tree = index(source)
        if tree["errors"]:
            return
        state.warnings.extend(suspended_dialogs(tree, source, path or "MapScript.galaxy"))
        # Wrappers use native names inside their bodies. A definition in
        # another include can shadow them even when that file has no calls.
        if any(name in destructive for _, _, name in tree["functions"]):
            return
        calls = [(i,fn) for i,_,_,fn,_ in tree["calls"] if fn in destructive]
        if calls:
            origins.append((path,source,tree["widgets"],calls))
    # Embedded GUI libraries share the exported file. A sentinel-only array
    # stores plain integers, even when some cells are never initialized.
    # No handle or getter is required, and no library source is rewritten.
    if "c_invalidDialog" in exported:
        tree = index(exported)
        if not tree["errors"]:
            if not files:
                for key,kind,wrapper,callback in tree["widgets"].get("dormant", ()):
                    if not key.startswith("libA55E0401_"):
                        state.dormant_widgets[key] = (kind,wrapper)
            # A second translation unit could publish the trigger itself,
            # even if it never names the action containing the screen button.
            shared_trigger = any(kind == "trigger" and name in state.include_names
                                 for name, kind, *_ in tree["state"]["globals"])
            if not shared_trigger:
                for fn in tree["widgets"].get("unusedActions", ()):
                    if not any(fn in src for src in files.values()):
                        state.unused_actions.add(fn)
            for key, readers in tree["widgets"].get("sentinelReads", ()):
                if (not state.include_names.intersection({key, "c_invalidDialogControlId", *readers})
                        and not any(fn in src for fn in readers for src in files.values())):
                    state.sentinel_reads[key] = readers
            for key,kind in tree["widgets"]["vacant"]:
                base = key.split("[",1)[0].split(".",1)[0]
                if ((base.startswith("gv_") or (base.startswith("lib") and "_gv_" in base))
                        and not base.startswith("libA55E0401_")
                        and not any(base in other for other in files.values())):
                    state.vacant_widgets[key] = kind
    if len(origins)!=1 or origins[0][0] is None:
        return
    path, source, facts, calls = origins[0]
    if facts["opaqueRetirement"] or any(fn not in destroy for _,fn in calls) or "UMSL47_" in source:
        return
    # Sentinel-only slots carry no engine identity. Keep their verified
    # value in the checkpoint even when the owner is a structure member.
    for field,kind in facts["vacant"]:
        base=field.split(".")[0]
        if base not in exported and all(base not in other for key,other in files.items() if key!=path):
            state.vacant_widgets[field]=kind
    from .delayed_labels import retain_labels
    others = [exported, *(v for k,v in files.items() if k != path)]
    source, countdowns, handles = ((source, {}, []) if any("TriggerAddEventDialogControl" in s for s in others)
                                    else retain_labels(source, others))
    from .variant_panels import retain_variants
    variants = []
    if not any("TriggerAddEventDialogControl" in s for s in others):
        source, panels, variants = retain_variants(source, facts, others)
        countdowns.update(panels)
    if countdowns:
        updated = index(source)
        if updated["errors"]:
            raise ValueError("Invalid generated label declarations")
        facts = updated["widgets"]
        calls = [(i,fn) for i,_,_,fn,_ in updated["calls"] if fn in destructive]
        files[path] = source
        for callback, local, owner, child, effects in handles:
            state.control_locals.setdefault(callback,set()).add(local)
            state.warnings.append(f"DelayedLabel50\t{owner}\t{child}\t{callback}\t{local}\t{",".join(effects)}")
    from .object_registry import remember_private
    constructors = dict(facts["constructors"])
    tree = index(source)
    lifecycle = core.WidgetSites(tree)
    sites, factories, direct, available = lifecycle.observe(state)
    # Freeze effects before instrumenting this include. The main script
    # alone cannot see private constructors, aliases or callback reads.
    from .registered_effects import isolated_effects, isolated_windows
    state.registered_effects.update(isolated_effects(
        facts, others, state.registered_clicks,
        remember=lambda registry: remember_private(state, path, facts, registry, source)))
    state.registered_windows.update(isolated_windows(facts, others))
    # The generated global has a single local borrower. The label plan
    # follows every read through the callback and proves the style baseline.
    for _, _, _, child, effects in handles:
        style = "libNtve_gf_SetDialogItemStyle"
        state.registered_effects[child] = ("c_triggerControlTypeLabel", sorted(set(effects)|{style}), [style])
    for parent, handler, flag, variants_, profile in variants:
        # The synthetic generation check borrows the parent. The closed
        # source profile predates this private reference.
        state.registered_windows[parent] = profile + ",DialogSetPosition"
        state.variant_panels[parent] = variants_
        state.warnings.append(f"VariantPanel50\t{parent}\t{handler}\t{flag}\t{','.join(variants_)}")
        for child in variants_:
            state.warnings.append(f"DelayedFactory48\tControl\t{child}\t{parent}")
            state.registered_effects[child] = ("c_triggerControlTypeImage", ["DialogControlSetSize"], [])
    if not sites and not factories:
        return
    edits, suffixes = lifecycle.slots(facts, state, source, others, direct)
    from .scalar_widgets import scalar_families
    state.scalar_widgets = {}
    state.inherited_labels = {}
    if not any("TriggerAddEventDialogControl" in text for text in others):
        delayed = {}
        links = {}
        equivalent = {}
        borrowed = lifecycle.preview(state, others)
        # A journaled list writer consumes the current handle without exporting
        # it. Narrow this exception to proven private scalar factory candidates.
        journaled = {name for name, family in state.registered_clicks.items()
                     if family.journaled and name in available}
        factory_tree = tree
        if journaled:
            factory_tree = dict(tree, widgets=dict(facts, unsafeScalar=set(facts["unsafeScalar"])-journaled))
        families = scalar_families(source, factory_tree, available, others, state.inherited_labels,
                                   delayed, links, equivalent, borrowed=borrowed, loop_children=state.loop_children,
                                   loop_payloads=state.loop_payloads)
        if borrowed:
            from .registered_effects import worker_profiles
            profiles = worker_profiles(facts, others)
            state.registered_effects.update({n: profiles[n] for n in borrowed
                                             if n in state.loop_children and n in profiles})
        for name, recipe in countdowns.items():
            if name not in available:
                raise ValueError(f"Missing generated UI ownership for {name}")
            families[name] = recipe
        # Each fixed cell owns its own constructor. Require the number of
        # distinct recipes to match both publications and AST creation sites.
        for name, (parent, body, _) in families.items():
            if not parent and isinstance(body, dict) and body and name.endswith("[]"):
                equivalent[name] = len(body)
        if equivalent:
            windows = isolated_windows(facts, others, equivalent)
            state.registered_windows.update({k: windows[k] for k in equivalent if k in windows})
        if links:
            from .relative_windows import reject_conflicts, closed_hosts
            reject_conflicts(families, links, state.guarded_widgets)
            for host, children, effects in closed_hosts(facts, families, links, others, state.registered_windows):
                state.relative_hosts[host] = (children, effects)
            for child, parent in sorted(links.items()):
                if child in families:
                    state.warnings.append(f"RelativeWindow48\tDialog\t{child}\t{parent}")
        for owner, (parent, body, members) in families.items():
            if parent or any(state.guarded_widgets.get(m,owner)!=owner for m in members):
                continue
            for name in (owner,*members):
                state.observed_widgets[name] = available[name]
                state.guarded_widgets.pop(name, None)
                if name in families:
                    state.scalar_widgets[name] = families[name]
                    if name in delayed:
                        parent, targets = delayed[name]
                        for target in targets:
                            state.warnings.append(f"DelayedFactory48\tControl\t{target}\t{parent}")
        state.delayed_siblings = [tuple(g) for g in core.delayed_siblings(tree, delayed, state.scalar_widgets)]
        for field,kind,pos in facts["registrations"]:
            if field in state.observed_widgets and field not in state.guarded_widgets:
                sites[pos] = "DialogControlLastCreated" if kind=="Control" else "DialogLastCreated"
    edits = dict(insertions=edits, sites=sites, calls=dict(calls), constructors=constructors,
                 factories=factories, suffixes=suffixes)
    files[path] = lifecycle.instrument(source, str(path), facts, state, others, edits)
