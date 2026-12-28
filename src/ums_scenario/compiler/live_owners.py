"""Connect surviving controls to their named dialog across Recovery bindings."""
from collections import Counter, defaultdict

from ..frontend.recovery_ast import index
from ..source import shape
from ..presentation import binding_key
from ..templates import galaxy


def project_parent(parent, child, projections, dimensions):
    """Project the child loop indices onto the named parent, after bounds checks."""
    axes = projections.get((shape(child), shape(parent)), set())
    if len(axes) != 1 or None in axes:
        return None
    axes = next(iter(axes))
    outer = dimensions.get(parent, ())
    inner = dimensions.get(child, ())
    if len(axes) != len(outer) or not axes:
        return None
    selectors = []
    for axis, (_, size) in zip(axes, outer):
        if isinstance(axis, str):
            if inner or not axis.isdecimal() or len(axis)>9 or str(int(axis))!=axis or int(axis)>=int(size):
                return None
            selectors.append(axis)
        elif type(axis) is int and 0 <= axis < len(inner) and int(inner[axis][1]) <= int(size):
            selectors.append(inner[axis][0])
        else:
            return None
    # Substitute simultaneously, including permutations such as [j][i].
    parts = parent.split("[")
    return parts[0] + "".join("[" + selector + "]" + part.split("]", 1)[1]
                              for selector, part in zip(selectors, parts[1:]))


def _literal_windows(facts, candidates, dimensions):
    """Match only uniquely registered, in-bounds dialog cells.

    A single computed writer can replace any literal slot. In that case
    decline the entire array, even if the other writers all use constants.
    """
    registered = defaultdict(list)
    for name, kind, pos in facts["registrations"]:
        if kind == "Dialog":
            registered[name].append(pos)
    slots = {(name, pos): slot for name, slot, pos in facts.get("literalSlots", ())}
    sites = defaultdict(list)
    literal_sites = dict(facts.get("dialogSlots", ()))
    for i, (name, kind, origin) in enumerate(facts["widgetOwners"]):
        if kind == "Dialog":
            sites[name].append((origin, literal_sites.get(i)))
    for name, positions in registered.items():
        if name not in candidates or not name.endswith("[]"):
            continue
        kind, path = candidates[name]
        axes = dimensions.get(path, ())
        if kind != "Dialog" or len(axes) != 1 or len(sites[name]) != len(positions):
            continue
        if not all(origin.startswith("#") for origin, _ in sites[name]):
            continue
        indices = [slots.get((name, pos)) for pos in positions]
        if None in indices or sorted(indices) != sorted(slot or "" for _, slot in sites[name]):
            continue
        # Multiple LastCreated reads can name one allocation. Preserve all
        # registrations above, then require a one-to-one site/cell relation.
        # Collapsing by constructor text would merge distinct allocations.
        by_cell = defaultdict(set)
        by_site = defaultdict(set)
        for origin, slot in sites[name]:
            by_cell[slot].add(origin)
            by_site[origin].add(slot)
        for slot, origins in by_cell.items():
            if len(origins) != 1 or len(slot) > 9 or not slot.isdecimal() or int(slot) >= int(axes[0][1]):
                continue
            origin = next(iter(origins))
            if len(by_site[origin]) == 1:
                yield origin, name[:-2] + "[" + slot + "]"


def resolve(tree, fields, dimensions=None, include_names=()):
    """Match typed scalar windows to controls, preserving all child indices.

    wholeRecords includes ordinary uses of integer handles. Only a record
    root can hide writes to its members via a whole-structure operation.
    """
    facts = tree.get("widgets")
    if tree["errors"] or not facts or facts.get("unknownRetirement", facts["all"]):
        return {}
    windows_only = facts.get("liveWindows", ())
    valid = {name for name, _, _ in windows_only if "[]" in name} - set(facts.get("badLiveWindows", ()))
    excluded = (set(facts["invalidWrites"]) - valid) | set(facts["destroyed"])
    projections = defaultdict(set)
    for child, parent, axes in facts.get("ownerIndices", ()):
        projections[child, parent].add(tuple(axes) if axes else None)
    whole = set(tree.get("wholeRecords", ()))
    globals_ = {name: kind for name, kind, *_ in tree["state"]["globals"]}
    candidates = {}
    for path, kind in fields.items():
        name = shape(path)
        root = name.split(".", 1)[0].split("[", 1)[0]
        if root in excluded or name in excluded or root not in globals_ or root in {"k","p","mask"}:
            continue
        if "." in name:
            if root in whole:
                continue
        elif globals_[root] != "int":
            continue
        if kind == "Control" or kind == "Dialog":
            candidates[name] = (kind, path)

    origins = defaultdict(set)
    windows = defaultdict(set)
    aliases = dict(facts.get("dialogAliases", ()))
    external_windows = {
        tag for field, role, tag in facts["widgetOwners"]
        if role == "Dialog" and field.split(".")[0].split("[")[0] in include_names
    }
    for site, parent, helper in facts.get("callerOwners", ()):
        if parent in external_windows:
            continue
        name, role, owner = facts["widgetOwners"][site]
        if (role == "Control" and owner == "?" and site not in aliases and helper not in include_names
                and name.split(".")[0].split("[")[0] not in include_names):
            aliases[site] = parent
    for site, parent, axes, helper in facts.get("parameterOwners", ()):
        name = facts["widgetOwners"][site][0]
        if site in aliases or any(key in include_names for key in
                (helper, parent.split(".")[0].split("[")[0], name.split(".")[0].split("[")[0])):
            continue
        aliases[site] = parent
        projections[name, parent].add(tuple(axes))
    for i, (name, kind, owner) in enumerate([*facts["widgetOwners"], *windows_only]):
        if kind == "Control":
            owner = aliases.get(i, owner)
        if name in candidates and candidates[name][0] == kind:
            origins[name].add(owner)
    for name, owners in origins.items():
        if candidates[name][0] == "Dialog" and len(owners) == 1:
            site = next(iter(owners))
            if site.startswith("#"):
                if "[]" not in name:
                    windows[site].add(name)
                windows[name].add(name)
    # A LastCreated handoff at a fixed array cell can identify a parent
    # without projecting a child loop index. Keep collisions ambiguous.
    if facts.get("dialogSlots"):
        for site, path in _literal_windows(facts, candidates, dimensions or {}):
            windows[site].add(path)
            windows[path].add(path)
    result = {}
    for name, owners in origins.items():
        kind, path = candidates[name]
        # A heterogeneous dialog array has no unique family-wide owner.
        # Resolve the selected cell against its independently proven origin.
        if kind == "Control" and len(owners) == 1:
            owner = next(iter(owners))
            if owner in candidates and candidates[owner][0] == "Dialog" and "[]" in owner and not (dimensions or {}).get(path):
                exact = project_parent(candidates[owner][1], path, projections, dimensions or {})
                if exact and windows.get(exact) == {exact}:
                    result[path] = exact
                continue
        if kind != "Control" or any(len(windows[owner]) != 1 for owner in owners):
            continue
        parents = set().union(*(windows[owner] for owner in owners))
        if len(parents) == 1:
            parent = parents.pop()
            if "[]" in parent:
                # A constructor position alone cannot identify its indexed slot.
                if owners != {parent}:
                    continue
                parent = project_parent(candidates[parent][1], path, projections, dimensions or {})
            if parent:
                result[path] = parent
    return result


def _distinct_slots(slots, dimensions):
    """Prove disjoint assignments even when a menu row is dynamic.

    Compare the fixed columns common to all writers. Projecting away every
    dynamic axis lets different players use the same physical menu layout.
    """
    if not dimensions or not slots:
        return False
    fixed = set(range(len(dimensions)))
    for slot in slots:
        if not slot or len(slot) != len(dimensions):
            return False
        for axis, (literal, (_, bound)) in enumerate(zip(slot, dimensions)):
            if literal.isidentifier():
                fixed.discard(axis)
            elif (not literal.isdecimal() or len(literal) > 9 or
                  str(int(literal)) != literal or int(literal) >= int(bound)):
                return False
    columns = sorted(fixed)
    return len(slots) == len({tuple(slot[i] for i in columns) for slot in slots})


def raw_kinds(tree, owners, dimensions, handoffs=None, builders=(), wait_sites=None, stock_anchors=()):
    """All writers must prove the same native type and resolved owner.

    A single loop writer can cover an entire family. For separate writer
    sites require disjoint fixed columns, never assume that two dynamic
    expressions select different controls.
    """
    facts = tree.get("widgets") or {}
    sites = facts.get("widgetOwners", ())
    writers = Counter(name for name, _, _ in sites)
    paths = {shape(path): path for path in owners}
    slots = defaultdict(list)
    kinds = defaultdict(list)
    replacements = set(facts.get("replacedControls", ()))
    # A relative layout stores a stable key, never the transient engine ID.
    # A scalar stock frame with an immutable layout path is rebound by
    # the layout pass. Other anchors must participate in this owner pass.
    anchors = defaultdict(set)
    for index, anchor in facts.get("relativeControls", ()):
        anchors[index].add(anchor)
    initial = Counter()
    seat_pairs = {frozenset(pair) for pair in facts.get("exclusiveSeats", ())}
    site_ids = defaultdict(set)
    from ..analysis.fixed_meters import fixed_links
    fixed = fixed_links(facts, owners, dimensions)
    raw = list(facts.get("rawControls", ()))
    for row, callers in facts.get("waitBorrows", ()):
        field = sites[row[0]][0]
        if callers and Counter(callers) == Counter((wait_sites or {}).get(field, ())):
            raw.append(row)
    for index, kind, indices, _ in raw:
        name, role, _ = sites[index]
        if role == "Control" and name in paths:
            child = paths[name]
            # A split builder can remove the anchor from the live pass.
            if anchors[index] and owners[child] in builders:
                continue
            if any(anchor not in paths or owners[paths[anchor]] != owners[child]
                   or (dimensions.get(paths[anchor]) != dimensions.get(child) and (index,anchor) not in fixed)
                   for anchor in anchors[index] if anchor not in stock_anchors):
                continue
            if index not in replacements:
                initial[name] += 1
            kinds[name].append(kind)
            site_ids[name].add(index)
            slots[name].append(indices)
    for name, family in kinds.items():
        path = paths[name]
        if family[0]=="c_triggerControlTypeProgressBar" and not dimensions.get(path):
            from ..analysis.control_plan import ControlPlan, projected_meter
            effects = [row[1:] for row in facts.get("controlEffects", ()) if row[0]==name]
            if (len(family)!=1 or owners[path] not in builders or "[" in owners[path]
                    or len(effects)!=1 or not projected_meter(ControlPlan.from_effects(path,family[0],effects[0]))):
                continue
        if family[0]=="c_triggerControlTypeProgressBar" and dimensions.get(path):
            from ..verification.graph_controls import seat_meter
            facts_for_name = [entry for entry in facts["controlEffects"] if entry[0]==name]
            if (len(family)!=1 or not site_ids[name] <= set(facts.get("seatMeters", ()))
                    or len(facts_for_name)!=1 or not seat_meter(*facts_for_name[0][1:5])
                    or owners[path] in builders or not owners[path].endswith("[i0]") or not path.endswith("[i0]")
                    or len(dimensions[path])!=1):
                continue
        if writers[name] != len(family) or len(set(family)) != 1:
            continue
        # Repeated assignments can share one physical slot if all but
        # the initial writer demonstrably retire the same indexed handle.
        if len(family) > 1:
            axes = dimensions.get(path)
            repeated = initial[name] <= 1 and axes and all(
                slot and len(slot) == len(axes) and all(axis.isidentifier() for axis in slot)
                for slot in slots[name]
            )
            # Two complementary branches publish one value per visited
            # player. Parent, property, routing and lifetime proofs still apply.
            exclusive = (axes and len(axes) == 1 and len(family) == 2
                         and family[0] == "c_triggerControlTypeButton"
                         and slots[name][0] == slots[name][1] and slots[name][0]
                         and len(slots[name][0]) == 1 and slots[name][0][0].isidentifier()
                         and frozenset(site_ids[name]) in seat_pairs)
            if not repeated and not exclusive and not _distinct_slots(slots[name], axes):
                # A cross-slot transition may overwrite a still-visible
                # button. Capture its previous ID at every real assignment.
                if (handoffs is None or owners[path] in builders or not axes or len(axes) != 1
                        or initial[name] == len(family) or family[0] != "c_triggerControlTypeButton"
                        or not all(slot and len(slot) == 1 and slot[0].isidentifier() for slot in slots[name])
                        or not handoffs.bind(path, slots[name], owners[path])):
                    continue
        yield path, family[0]


def split_indexed_children(tree, owners, kinds, builders, alternatives, report):
    """Prove which child allocations are outside each generated builder.

    A trailing constructor may have been projected without its indexed
    assignment. Remove only that exact tail. Children created after the
    projection can share the window without truncating its constructor.
    """
    starts = defaultdict(list)
    facts = tree.get("widgets") or {}
    for site, _, _, offset in facts.get("rawControls", ()):
        starts[facts["widgetOwners"][site][0]].append(offset)

    # A complete projected assignment can verify the child against its
    # parent even when a separate allocation would duplicate that child.
    assignments = defaultdict(list)
    for name, role, offset in facts.get("registrations", ()):
        if role == "Control":
            assignments[name].append(offset)
    projections = {}
    literal_writes = {}

    def ordered_cells(widgets, name):
        return [cell for _, cell in sorted((offset, cell)
                for field, cell, offset in widgets.get("literalSlots", ()) if field==name)]

    def complete_cells(parent, name):
        # A family with several literal claims can reuse projected IDs
        # only when the builder writes the same distinct cells in order.
        expected = ordered_cells(facts, name)
        return (len(expected)==len(assignments[name]) and len(set(expected))==len(expected)
                and ordered_cells(literal_writes[parent], name)==expected)

    def writes(parent, name):
        # The builder can drop a tail while still spanning its source range.
        # Inspect the actual output before relying on its returned handles.
        if parent not in projections:
            replay = index("void ProjectControls(){\n" + builders[parent] + "\n}")
            found = () if replay["errors"] else replay["widgets"].get("registrations", ())
            literal_writes[parent] = replay.get("widgets", {})
            projections[parent] = Counter(field for field, role, _ in found if role == "Control")
        return projections[parent][name]

    trimmed = {}
    for path, parent in list(owners.items()):
        if parent not in builders:
            continue
        spec = alternatives.get(parent)
        name = shape(path)
        proven = False
        if (path in kinds and spec and builders[parent] == spec[0] and "[" not in parent
                and starts[name]):
            inside = [pos for pos in starts[name] if spec[1] <= pos < spec[2]]
            if not inside:
                proven = True
            elif len(spec) == 5 and spec[3] == name and len(inside) == 1:
                trimmed[parent] = spec[4]
                proven = True
        if proven:
            report.append(f"SplitChild48\tControl\t{path}\t{parent}")
        else:
            # Keep the owner check only for a complete in-builder family.
            # Mixed allocations and trimmed projections need separate proof.
            included = (spec and len(spec) == 3 and builders[parent] == spec[0]
                        and assignments[name] and "[" not in parent
                        and all(spec[1] <= pos < spec[2] for pos in assignments[name]))
            if (included and path in kinds and writes(parent, name) == len(assignments[name])
                    and (len(assignments[name]) == 1 or kinds[path].startswith("UMSF48_Cell")
                         or complete_cells(parent, name))):
                # PrepareRaw reuses a positive ID from the parent and only
                # allocates a missing child. An absent record clears the slot.
                if len(assignments[name])>1 and not kinds[path].startswith("UMSF48_Cell"):
                    cells = ",".join(ordered_cells(facts, name))
                    report.append(f"ProjectedSlots49\tControl\t{path}\t{parent}\t{cells}")
                report.append(f"ProjectedChild48\tControl\t{path}\t{parent}")
                continue
            if not included:
                del owners[path]
            kinds.pop(path, None)
    builders.update(trimmed)


def guarded_children(tree, fields, dimensions, builders, alternatives, owners, raw, report, source="", include_names=()):
    """Test a cursor hypothesis without affecting the static owner graph.

    A foreign call may change LastCreated. Only a separate, typed allocation
    outside a known replay body is eligible. LiveOwner must verify its actual
    parent at capture, preflight and restore. Keep the opaque origin visible.
    """
    facts=tree.get("widgets") or {}
    guesses=dict(facts.get("cursorCandidates", ()))
    if not guesses or not builders:
        return
    candidates=set()
    sites=[]
    for i,(name,kind,parent) in enumerate(facts["widgetOwners"]):
        if kind=="Control" and parent=="?" and i in guesses:
            candidates.add(name)
            parent=guesses[i]
        sites.append((name,kind,parent))
    shadow=dict(tree,widgets=dict(facts,widgetOwners=sites,parameterOwners=()))
    possible=resolve(shadow,fields,dimensions,include_names)
    # Only the injected hide wrapper leaves the handle alive. An author
    # function with the same spelling does not establish that fact.
    retained=galaxy("RetainDialog") in source and sum(
        name=="UMSL47_HideDialog" for _,_,name in tree["functions"])==1
    stable={name for name,count,_,_,escapes in facts.get("windowEffects", ())
            if count==1 and (not escapes or (retained and escapes==["UMSL47_HideDialog"]))}
    proposed={child:parent for child,parent in possible.items()
              if child not in owners and shape(child) in candidates and parent in builders
              and parent in stable and not any(
                  path.split("[",1)[0].split(".",1)[0] in include_names for path in (parent,child))}
    from ..analysis.cursor_flow import linked_widgets
    facts=linked_widgets(facts, include_names, guarded={shape(path) for path in proposed})
    kinds=dict(raw_kinds(dict(tree,widgets=facts),proposed,dimensions,builders=builders))
    starts=defaultdict(list)
    for site,_,_,offset in facts.get("rawControls", ()):
        starts[sites[site][0]].append(offset)
    for child,parent in proposed.items():
        spec=alternatives.get(parent)
        if child not in kinds or not spec or builders[parent]!=spec[0] or "[" in parent:
            continue
        # Never trim the replay body based on a dynamic cursor.
        positions=starts[shape(child)]
        if positions and all(pos>=spec[2] for pos in positions):
            report.append(f"SplitChild48\tControl\t{child}\t{parent}")
            owners[child]=parent
            raw[child]=kinds[child]
            report.append(f"CursorGuard49\tControl\t{child}\t{parent}")


def _retained_labels(facts, owners, builders, includes, report):
    """Allow one initial publication and only immediate hide/create replacements."""
    from ..analysis.object_registry import ObjectRegistry
    if not facts.get("retainedLabels"):
        return
    registry = ObjectRegistry(facts)
    bindings = Counter(line.split("\t", 3)[3].split(".",1)[0] + ":" + line.split("\t")[2]
                       for line in report if line.startswith("Supported\ttrigger\t"))
    for field, parent, sequence, indices, helpers in facts["retainedLabels"]:
        if (owners.get(field)!=parent or parent not in builders or not helpers
                or len(sequence)<2 or len(indices)!=len(sequence)
                or any(name in includes for name in (field,parent,*helpers))
                or any(name in includes for step in sequence for name in step)):
            continue
        plan = registry.sequence(field, parent, indices, "c_triggerControlTypeLabel")
        if (not plan or plan.makers!=("libNtve_gf_CreateDialogItemLabel",)
                or not plan.routable(()) or plan.baseline or plan.writes!={"DialogControlSetVisible"}):
            continue
        if all(bindings[f"Single startup binding {callback}, TriggerAddEventPlayerPropChange:{handle}"]==1
               for callback,handle in sequence):
            yield field, sequence


def emit(source, fields, exclude, report, lines, rows, raw, builders, alternatives,
         handoffs=None, aliases=None, wait_sites=None, stock_anchors=(), include_names=(), library_graph=None, cursor_tree=None):
    """Never claim a field already handled by a specialized restore route."""
    if not fields or "DialogControl" not in source:
        return {}
    dimensions = {p: loops for p, _, loops in rows}
    from ..analysis.cursor_flow import linked_widgets
    original = tree = cursor_tree or index(source)
    if tree.get("widgets") and not tree["errors"]:
        tree = dict(tree, widgets=linked_widgets(tree["widgets"], include_names))
    owners = resolve(tree, {p:t for p,t in fields.items() if p not in exclude}, dimensions, include_names)
    raw.update(raw_kinds(tree, owners, dimensions, handoffs, builders, wait_sites, stock_anchors))
    from .cell_ranges import candidates as cell_candidates, selector, bind_ranges
    mixed = dict(cell_candidates(tree, owners, dimensions, raw))
    raw.update({path: selector(path)+"(i0)" for path in mixed})
    retained = dict(_retained_labels(tree.get("widgets", {}), owners, builders, include_names, report))
    raw.update(dict.fromkeys(retained,"c_triggerControlTypeLabel"))
    split_indexed_children(tree, owners, raw, builders, alternatives, report)
    for field, sequence in retained.items():
        if field in raw:
            steps = "\t".join(callback+":"+handle for callback,handle in sequence)
            report.append(f"RetainedLabel50\tControl\t{field}\t{owners[field]}\t{steps}")
    guarded_children(original, {p:t for p,t in fields.items() if p not in exclude}, dimensions,
                     builders, alternatives, owners, raw, report, source, include_names)
    if library_graph is not None:
        from ..analysis.cursor_dependencies import describe
        describe(tree.get("widgets", {}), library_graph, report)
        from ..analysis.dialog_roots import describe as describe_roots
        describe_roots(source, tree.get("widgets", {}), library_graph, report)
    if tree.get("widgets", {}).get("branchFactories"):
        from .branch_factories import bind_branches
        bind_branches(tree, fields, exclude, builders, dimensions, owners, raw, report, include_names)
    if owners:
        bind_ranges(mixed, raw, lines, report)
        from .selections import linked_constructors
        linked_constructors(tree, owners, dimensions, raw, aliases or {}, builders)
        lines.append(galaxy("LiveOwner"))
        for path, parent in sorted(owners.items()):
            report.append(f"LiveOwnerCheck\tControl\t{path}\t{parent}")
        for path, kind in sorted(raw.items()):
            report.append(f"LiveControl48\tControl\t{path}\t{owners[path]}\t{kind}")
    return owners


def guard(stmt, field, parent, save, kind, displaced=False, cursor=False):
    flag = "true" if save else "false"
    prefix = f"if (!UMSF48_LiveOwner(k,{field},{parent},{flag})) {{ return; }} "
    if kind:
        args = f"k,{field},{parent},{kind}"
        if displaced:
            prefix += f"if (!UMSF48_DisplacedIO(k,{parent},{kind},{flag})) {{ return; }} "
        if save:
            prefix += f"if (!UMSF48_SaveRaw({args})) {{ return; }} "
            if cursor:
                owner=binding_key(parent, "Dialog")
                prefix += f'if (!UMSF49_CursorOwner(k,"{owner}",{field},{parent},0)) {{ return; }} '
        else:
            prefix += f'if (!UMSF48_CheckRaw({args},false,"")) {{ return; }} '
            prefix += f"{field}=UMSF48_PrepareRaw({args}); "
    return prefix + stmt


def preflight(checks, key_line, path, parent, loops, kind, rebuild_parent, displaced=False, edge=None, profile=False, built=False, sample=0, panel=None, cursor=False, sibling=None, named=None, fixed_meter=None):
    """Check current indexed slots before rollback, then recheck on use.

    Global symbols here start with gv_ or a library prefix, so the generated
    preflight locals k and i0..iN cannot shadow an owner.
    """
    for index, size in loops:
        checks.append(f"        {index}=0; while ({index}<{size}) {{")
    # Large grids often have many vacant cells. Keep even the diagnostic
    # key construction off the empty path, as well as native owner reads.
    if not kind:
        checks.append(f"        if ({path}>0) {{")
    checks.extend((key_line, f"            if (!UMSF48_LiveOwner(k,{path},{parent},true)) {{ return false; }}"))
    if kind:
        if displaced:
            check = f"!UMSF48_CheckDisplaced(k,{parent},{kind},true)"
            if profile:
                # A missing parent is valid only for a new session with no
                # current history and a fully recoverable saved window.
                ref = edge.bank_key()
                checks.append(f'            if ({parent}<=0 && UMS_LoadInt(k+"Old48")>1 && UMSF48_DisplacedCount(k)==0) {{')
                checks.append(f'                if (!UMS_LoadBool({ref}+"Live") || !UMSF49_WindowRecord({ref})) {{ return false; }}')
                checks.append(f"            }} else if ({check}) {{ return false; }}")
                checks.append(f"            if (!UMSF49_GraphHistory(k,{parent},{kind},true)) {{ return false; }}")
            else:
                checks.append(f"            if ({check}) {{ return false; }}")
        owner_key = binding_key(parent, "Dialog") if rebuild_parent else ""
        ref = edge.bank_key() if edge else f'"{owner_key}"'
        checks.append(f'            if (!UMSF48_CheckRaw(k,{path},{parent},{kind},true,{ref})) {{ return false; }}')
        if cursor:
            checks.append(f'            if (!UMSF49_CursorOwner(k,{ref},0,0,1)) {{ return false; }}')
        if built:
            checks.append(f"            if (!UMSF49_Built(k,0,0,{kind},true,true)) {{ return false; }}")
        if named:
            from ..analysis.ui_graph import grid_key
            checks.append(f"            if (!UMSF49_NamedAnchor(k,{grid_key(named[0])},0,true,i0<{named[1]})) {{ return false; }}")
        if sibling:
            from ..analysis.ui_graph import grid_key
            checks.append(f"            if (!UMSF49_GridAnchor(k,{grid_key(sibling)},0,true)) {{ return false; }}")
        if profile and fixed_meter is not None:
            checks.append(f"            if (!UMSF50_FixedMeter(k,{path},i0,{fixed_meter},true)) {{ return false; }}")
        if profile:
            guard = "UMSF50_Meter" if kind=="c_triggerControlTypeProgressBar" else "UMSF49_GraphControl"
            checks.append(f"            if (!{guard}(k,0,0,{kind},true)) {{ return false; }}")
        if panel:
            target = binding_key(panel[0], "Control")
            checks.append(f'            if (!UMSF49_PanelAnchor(k,"{target}",0,{panel[1]},true)) {{ return false; }}')
        if sample:
            checks.append(f"            if (!UMSF49_SampleRecord(k,0,{kind},{sample},true)) {{ return false; }}")
    else:
        checks.append("        }")
    for index, _ in reversed(loops):
        checks.append(f"        {index}+=1; }}")
