"""Register UI identities in editable includes, using Recovery call spans."""
from collections import Counter, defaultdict

from ..frontend.recovery_ast import index
from ..templates import galaxy


def helper_diagnostics(path, source, tree, captured=()):
    """Report source evidence independently of runtime ownership and replay."""
    if tree["errors"] or not tree.get("widgets"):
        return ""
    records=tree["widgets"].get("helperControls", ())
    anonymous = tree["widgets"].get("unboundChildren", ())
    if not records and not anonymous:
        return ""
    from bisect import bisect_left
    lines=[i for i,c in enumerate(source) if c=="\n"]
    result=[]
    affected={}
    for parent, creator, pos, owner in sorted(anonymous, key=lambda row: row[2]):
        if (parent, creator, bisect_left(lines,pos)+1) in captured:
            continue
        result.append(f"UnboundDialogChild\t{path}\t{owner}\t{parent}\t{creator}\tline {bisect_left(lines,pos)+1}\n")
    placements={name:(pos,x,y) for name,pos,x,y in tree["widgets"].get("placements", ())}
    for field, helper, slot, parent, created, assigned, owner in sorted(records,key=lambda r:r[5]):
        if not source.startswith(helper,created) or not source.startswith("DialogControlLastCreated",assigned):
            raise ValueError(f"Mismatched helper assignment span in {path}")
        tag="ControlHelperBinding" if parent and "?" not in parent else "ControlHelperOrigin"
        result.append(f"{tag}\t{path}\t{owner}\t{field}\t{helper}\targ {slot}\t{parent}"
                      f"\tcall line {bisect_left(lines,created)+1}\tbinding line {bisect_left(lines,assigned)+1}\n")
        if helper in placements and "[]" in field:
            affected.setdefault(helper,[]).append((owner,field,bisect_left(lines,created)+1))
    for helper,sites in affected.items():
        pos,x,y=placements[helper]
        locations=", ".join(f"{owner}.{field} (line {line})" for owner,field,line in sites)
        result.append(f"ControlPositionBranch\t{path}\t{helper}\tif line {bisect_left(lines,pos)+1}"
                      f"\tEmpty true branch keeps ({x}, {y}). Repeated controls may overlap."
                      f"\t{len(sites)} indexed assignments\t{locations}\n")
    return "".join(result)


def _delayed_siblings(tree, delayed, families):
    """Use only top-level, single-site claims in one construction sequence.

    Separate callbacks can interleave. Their positions in a file do not
    establish a stacking order. Repeated factories have no unique site.
    """
    targets = {target: owner for name, (owner, slots) in delayed.items()
               if name in families for target in slots}
    sites = sorted((pos, owner, target)
                   for owner, target, pos, _ in tree["widgets"]["delayedChildren"]
                   if targets.get(target) == owner)
    if not sites:
        return []
    groups = defaultdict(list)
    functions = iter(sorted(tree["functions"]))
    current = next(functions, None)
    for pos, owner, target in sites:
        while current and current[1] <= pos:
            current = next(functions, None)
        if current and current[0] <= pos:
            groups[current[0], owner].append(target)
    return [tuple(group) for group in groups.values() if len(group) > 1]


def _delayed_parents(source, facts, claims, state, path):
    """Only reconnect constructors dominated by a proven scalar registration.

    The wait may have changed the engine's last dialog. A sibling using the
    named panel after the yield is required in addition to the creation site.
    """
    from collections import Counter, defaultdict
    from ..presentation import binding_key

    counts = Counter(name for name, kind, _ in facts["registrations"] if kind == "Dialog")
    for owner, binding, start, end, handler in facts.get("delayedParents", ()):
        if counts[owner] != 1 or owner not in state.scalar_widgets or binding not in claims:
            continue
        key = binding_key(owner, "Dialog")
        if claims[binding][1] != f'UMSL47_Claim("{key}",false,':
            continue
        if source[start:end] != "DialogLastCreated()":
            continue
        line = source.count("\n", 0, start) + 1
        state.warnings.append(f"DelayedParent48\t{owner}\t{handler}\t{path}:{line}")
        yield start, (end, owner)


def suspended_dialogs(tree, source, filename):
    """Report source-order dependencies, without claiming a path is reachable."""
    facts = tree.get("widgets", {})
    if not facts.get("localRetirements") or tree["errors"]:
        return
    children = defaultdict(set)
    origins = defaultdict(set)
    aliases = dict(facts["dialogAliases"])
    for index_, (field, kind, parent) in enumerate(facts["widgetOwners"]):
        if kind == "Control":
            host = aliases.get(index_, parent)
            children[host].add(field)
            origins[field].add(host)
    waits = defaultdict(list)
    for position, _, function, action, _ in tree["calls"]:
        if action == "Wait" and 0 <= function < len(tree["functions"]):
            waits[tree["functions"][function][2]].append(position)
    for index_, host in sorted(facts["localRetirements"]):
        local, _, stop, function = facts["widgetRetirements"][index_]
        start = int(host[1:])
        pauses = [pos for pos in waits[function] if start < pos < stop]
        if not pauses or not children[host]:
            continue
        first, last = (source.count("\n", 0, pos) + 1 for pos in (start, stop))
        for field in sorted(children[host]):
            evidence = "multiple parent sites" if len(origins[field]) > 1 else "single parent site"
            yield (f"SuspendedDialog49\tControl\t{field}\t{function}\t{local}\t"
                   f"{filename}:{first}-{last}\t{len(pauses)} Wait sites\t{evidence}")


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
    other_files = [exported, *(v for k,v in files.items() if k != path)]
    source, countdowns, handles = ((source, {}, []) if any("TriggerAddEventDialogControl" in s for s in other_files)
                                    else retain_labels(source, other_files))
    from .variant_panels import retain_variants
    variants = []
    if not any("TriggerAddEventDialogControl" in s for s in other_files):
        source, panels, variants = retain_variants(source, facts, other_files)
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
    sites = {}
    by_path = {}
    observed_sites = facts["registrations"] + facts["directWidgets"]
    for field,kind,pos in observed_sites:
        if "?" in field or field in facts["invalidWrites"]:
            continue
        by_path.setdefault(field,set()).add(kind)
    for field,kind,pos in observed_sites:
        if by_path.get(field) != {kind} or (field in state.guarded_widgets and kind!="Dialog"):
            continue
        state.observed_widgets[field] = kind
        sites[pos] = "DialogControlLastCreated" if kind=="Control" else "DialogLastCreated"
    # Freeze effects before instrumenting this include. The main script
    # alone cannot see private constructors, aliases or callback reads.
    from .registered_effects import isolated_effects, isolated_windows
    others = [exported, *(v for k,v in files.items() if k != path)]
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
    factories = set()
    for field, end in facts.get("factorySites", []):
        if (field in facts["invalidWrites"] or field in state.guarded_widgets
                or "?" in field or by_path.get(field, {"Control"}) != {"Control"}):
            continue
        state.observed_widgets[field] = "Control"
        factories.add(end)
    direct = {field for field, _, _ in facts["directWidgets"]}
    if not sites and not factories:
        return
    recipes = {}
    from ..presentation import binding_key
    slot_calls = {}
    for key, parent, args, index_name, end, factory in facts.get("recipes", ()):
        base = key.split("[",1)[0].split(".",1)[0]
        if (key not in direct and key in state.observed_widgets and base not in exported
                and all(base not in other for f,other in files.items() if f!=path)):
            recipes[key] = (parent,(factory,tuple(args),end))
            slot_calls[key] = (index_name,end)
    from .anonymous_slots import plan_anonymous
    edits, covered = plan_anonymous(facts, recipes, state, source, [exported, *files.values()])
    # Never introduce an empty window in place of anonymous artwork.
    # Preserve the old observation route until its children are captured.
    for key, *_ in facts.get("unboundChildren", ()):
        if key not in covered and key in recipes:
            del recipes[key]
    state.widget_recipes = {key: pair for key,pair in recipes.items()
                            if not pair[0] or recipes.get(pair[0],(None,))[0]==""}
    # Record the observed generation in the original assignment. Only a
    # simple array index is allowed, so this never repeats a computed call.
    suffixes = {}
    for field,kind,pos in facts["registrations"]:
        if field not in state.widget_recipes:
            continue
        slot, end = slot_calls[field]
        key = binding_key(field.replace("[]","[i0]"),kind)
        target = field.replace("[]",f"[{slot}]")
        suffixes[end] = f' UMSL47_Claim("{key}_"+IntToString({slot}),{str(kind=="Control").lower()},{target});'
    from .scalar_widgets import scalar_families, stamp_edits
    other_sources = [exported, *(text for key,text in files.items() if key!=path)]
    tree = index(source)
    state.scalar_widgets = {}
    state.inherited_labels = {}
    if not any("TriggerAddEventDialogControl" in text for text in other_sources):
        available = {name:next(iter(kinds)) for name,kinds in by_path.items() if name not in direct and len(kinds)==1}
        delayed = {}
        links = {}
        equivalent = {}
        from .anonymous_slots import borrowed_claims
        borrowed = borrowed_claims(tree, state, other_sources, {}, preview=True)
        # A journaled list writer consumes the current handle without exporting
        # it. Narrow this exception to proven private scalar factory candidates.
        from .registered_effects import ListFamily
        journaled = {name for name, family in state.registered_clicks.items()
                     if isinstance(family, ListFamily) and family.writers and name in available}
        factory_tree = tree
        if journaled:
            factory_tree = dict(tree, widgets=dict(facts, unsafeScalar=set(facts["unsafeScalar"])-journaled))
        families = scalar_families(source, factory_tree, available, other_sources, state.inherited_labels,
                                   delayed, links, equivalent, borrowed=borrowed, loop_children=state.loop_children,
                                   loop_payloads=state.loop_payloads)
        if borrowed:
            from .registered_effects import worker_profiles
            profiles = worker_profiles(facts, other_sources)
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
        state.delayed_siblings = _delayed_siblings(tree, delayed, state.scalar_widgets)
        for field,kind,pos in facts["registrations"]:
            if field in state.observed_widgets and field not in state.guarded_widgets:
                sites[pos] = "DialogControlLastCreated" if kind=="Control" else "DialogLastCreated"
    indexed = {name for name,(_,body,_) in state.scalar_widgets.items() if isinstance(body,dict)}
    claims = stamp_edits(tree, state.scalar_widgets, indexed)
    # A mixed array gets one concrete key for every written slot. Some
    # identities have no reproducible factory but still hold live dialogs.
    cell_writers = Counter()
    for field,slot,start in facts["literalSlots"]:
        if field in indexed and state.observed_widgets[field]=="Dialog":
            target=field[:-2]+"["+slot+"]"
            if target not in state.scalar_widgets[field][1]:
                if start not in claims:
                    raise ValueError(f"Missing indexed window stamp for {target}")
                cell_writers[target]+=1
    state.observed_cells.update(cell_writers)
    for target,count in sorted(cell_writers.items()):
        state.warnings.append(f"ObservedCell48\tDialog\t{target}\t{count}")
    # A replay constructor cannot stand in for a missing original writer.
    counts = Counter((key, kind) for key, kind, _ in facts["registrations"]
                     if key in state.scalar_widgets and key not in indexed and "[" not in key)
    for (key, kind), count in sorted(counts.items()):
        if count > 1:
            state.warnings.append(f"RepeatedClaims48\t{kind}\t{key}\t{count}")
    from .anonymous_slots import borrowed_claims
    borrowed_claims(tree, state, other_sources, claims)
    for _, _, members in state.scalar_widgets.values():
        for name in members:
            if name in facts.get("borrowedOnly", ()) and name not in state.borrowed_controls:
                raise ValueError(f"Missing worker binding for reconstructed array {name}")
    from .widget_claims import claim_observed_fields, claim_branch_controls
    branches = claim_branch_controls(tree, state, other_sources, factories)
    claim_observed_fields(tree, state, other_sources, claims, sites)
    sites.update(calls)
    sites.update(constructors)
    # All insertions and substitutions refer to original source offsets.
    # Do not let a parent replacement swallow a registration or claim.
    replacements = dict(_delayed_parents(source, facts, claims, state, path))
    for i, fn in sites.items():
        if not source.startswith(fn, i):
            raise ValueError("Mismatched UI registration span")
        prefix = ""
        if i in claims:
            end, prefix = claims[i]
            if not i < end <= len(source) or source[end - 1] != ")":
                raise ValueError("Mismatched UI claim span")
            edits[end] = ")" + edits.get(end, "")
        edits[i] = edits.get(i, "") + prefix + "UMSL47_"
    for i in factories | suffixes.keys():
        if i <= 0 or source[i - 1] != ";":
            raise ValueError("Mismatched UI factory or slot span")
        register = " UMSL47_DialogControlLastCreated();" if i in factories else ""
        edits[i] = branches.get(i, register) + suffixes.get(i, "") + edits.get(i, "")
    parts = []
    cursor = 0
    for pos in sorted(edits.keys() | replacements.keys()):
        if pos < cursor or (pos in edits and pos in replacements):
            raise ValueError("Overlapping UI registration and parent binding")
        end, insertion = replacements.get(pos, (pos, edits.get(pos)))
        parts.extend((source[cursor:pos], insertion))
        cursor = end
    parts.append(source[cursor:])
    source = "".join(parts)
    # Once the whole source is observed, use the same parent generation for
    # every control. A creation with no registered parent must stay unknown.
    # The script may be included before the mod. This part uses natives only.
    stamps = galaxy("WidgetSlot") if suffixes or claims or branches else ""
    # Downstream analysis inventories native calls in emitted includes.
    # An unused bulk-deletion wrapper would invent a map-wide retirement.
    bulk = galaxy("ClearDialogChildren48") if any(fn == "DialogControlDestroyAll" for _, fn in calls) else ""
    files[path] = "\n".join((galaxy("WidgetIdentity"), bulk, stamps, source))
