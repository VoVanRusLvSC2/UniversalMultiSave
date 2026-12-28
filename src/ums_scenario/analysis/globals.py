"""Find persistent map-owned Galaxy variables without assuming GUI name prefixes."""

import re
from dataclasses import dataclass, field

from ..parser.lexer import pairs, tokens
from .dialog_roots import LibraryGraph
from ..source import clean, discover


def declarations(source):
    """Walk top-level declarations. Skip whole bodies, prototypes and initializers."""
    stream = list(tokens(source))
    match = pairs(stream)
    i = 0
    while i < len(stream):
        if stream[i].text == "include" and i + 1 < len(stream):
            i += 2
            continue
        if stream[i].text == ";":
            i += 1
            continue
        start = i
        while i < len(stream) and stream[i].text not in (";", "{"):
            i = match.get(i, i) + 1
        if i >= len(stream):
            return
        if stream[i].text == "{":
            if stream[start].text == "struct" and i == start + 2:
                yield (
                    "struct",
                    stream[start + 1].text,
                    source[stream[i].end : stream[match[i]].start],
                    None,
                )
            i = match[i] + 1
            continue
        end = i
        i += 1
        if stream[start].text == "const":
            if (
                start + 4 < end
                and stream[start + 1].text == "int"
                and stream[start + 3].text == "="
            ):
                yield (
                    "const",
                    stream[start + 2].text,
                    (),
                    [t.text for t in stream[start + 4 : end]],
                )
            continue
        if stream[start].text in ("native", "typedef", "return"):
            continue
        kind = stream[start].text
        j = start + 1
        # References are not plain values. Preserve the declaration in the
        # report rather than silently dropping the whole field.
        if (
            kind in {"funcref", "structref", "arrayref"}
            and j < end
            and stream[j].text == "<"
        ):
            while j < end and stream[j].text != ">":
                j += 1
            j += 1
        dimensions = []
        while j < end and stream[j].text == "[":
            dimensions.append([t.text for t in stream[j + 1 : match[j]]])
            j = match[j] + 1
        if j >= end or stream[j].kind != "name":
            continue
        if j + 1 < end and stream[j + 1].text == "(":
            continue
        while j < end and stream[j].kind == "name":
            yield kind, stream[j].text, dimensions, None
            j += 1
            while j < end and stream[j].text != ",":
                j = match.get(j, j) + 1
            j += 1


def extent(expr, constants):
    """Accept positive literal sizes and checked sums of named integer constants."""
    if len(expr) % 2 == 0:
        return None
    size = 0
    for i in range(0, len(expr), 2):
        atom = expr[i]
        n = int(atom) if atom.isdecimal() and len(atom) < 10 else constants.get(atom)
        if n is None or (i and expr[i - 1] not in ("+", "-")):
            return None
        size += -n if i and expr[i - 1] == "-" else n
    return size if 0 < size <= 2147483647 else None


class StagedBindings(dict):
    """Keep the original destination list and the compiler's slot layout together."""

    def __init__(self):
        super().__init__()
        self.frames = {}
        self.staged_images = {}

    def record(self, owner, destinations, fields, cases=()):
        self.staged_images[owner] = tuple(cases)
        self.frames[owner] = (tuple(destinations), dict(fields))

    def clear(self):
        super().clear()
        self.frames.clear()
        self.staged_images.clear()


@dataclass
class ScriptState:
    rows: list = field(default_factory=list)
    named_inputs: dict = field(default_factory=dict, init=False)
    marker_clocks: dict = field(default_factory=dict, init=False)
    unit_inputs: dict = field(default_factory=dict, init=False)
    key_inputs: dict = field(default_factory=dict, init=False)
    circle_events: dict = field(default_factory=dict, init=False)
    local_panels: list = field(default_factory=list, init=False)
    staged_bindings: StagedBindings = field(default_factory=StagedBindings, init=False)
    external_sizes: dict = field(default_factory=dict)
    unused_banks: set = field(default_factory=set)
    timed_effects: set = field(default_factory=set)
    hints: dict = field(default_factory=dict)
    roots: set = field(default_factory=set)
    include_names: set = field(default_factory=set)
    private_include_names: set = field(default_factory=set)
    include_actions: set = field(default_factory=set)
    startup_imports: frozenset = field(default_factory=frozenset)
    handles: set = field(default_factory=set)
    warnings: list = field(default_factory=list)
    scripts: set = field(default_factory=set)
    aliases: dict = field(default_factory=dict)
    widgets: dict = field(default_factory=dict)
    guarded_widgets: dict = field(default_factory=dict)
    unused_actions: set = field(default_factory=set)
    screen_callbacks: set = field(default_factory=set)
    sentinel_reads: dict = field(default_factory=dict)
    vacant_widgets: dict = field(default_factory=dict)
    dormant_widgets: dict = field(default_factory=dict)
    source_evidence: dict = field(default_factory=dict)
    observed_widgets: dict = field(default_factory=dict)
    direct_claims: set = field(default_factory=set)
    branch_claims: dict = field(default_factory=dict)
    borrowed_controls: set = field(default_factory=set)
    control_locals: dict = field(default_factory=dict)
    scroll_labels: dict = field(default_factory=dict)
    wait_control_sites: dict = field(default_factory=dict)
    anonymous_widgets: dict = field(default_factory=dict)
    panel_templates: dict = field(default_factory=dict)
    panel_roots: dict = field(default_factory=dict)
    panel_shells: dict = field(default_factory=dict)
    panel_rows: dict = field(default_factory=dict)
    registered_windows: dict = field(default_factory=dict)
    relative_hosts: dict = field(default_factory=dict)
    registered_clicks: dict = field(default_factory=dict)
    registered_effects: dict = field(default_factory=dict)
    private_images: dict = field(default_factory=dict)
    widget_recipes: dict = field(default_factory=dict)
    scalar_widgets: dict = field(default_factory=dict)
    loop_children: dict = field(default_factory=dict)
    loop_payloads: dict = field(default_factory=dict)
    delayed_siblings: list = field(default_factory=list)
    variant_panels: dict = field(default_factory=dict)
    observed_cells: set = field(default_factory=set)
    inherited_labels: dict = field(default_factory=dict)
    startup_regions: tuple = ()
    shape_families: tuple = ()
    region_arguments: tuple = ()
    region_batches: list = field(default_factory=list)
    observed_batches: set = field(default_factory=set)
    local_events: dict = field(default_factory=dict)
    union_candidates: dict = field(default_factory=dict)
    union_events: dict = field(default_factory=dict)
    mutable_geometry: set = field(default_factory=set)
    camera_sites: int = 0
    mixed_regions: dict = field(default_factory=dict)
    rectangle_candidates: dict = field(default_factory=dict)
    private_shapes: dict = field(default_factory=dict)
    shape_inputs: dict = field(default_factory=dict)
    identities: dict = field(default_factory=dict)
    region_ids: tuple = ()
    motion_ids: tuple = ()
    placed_origins: set = field(default_factory=set)
    scope_regions: dict = field(default_factory=dict)
    reset_members: dict = field(default_factory=dict)
    region_names: tuple = ()
    point_ids: tuple = ()
    unit_ids: tuple = ()
    placed_listeners: tuple = ()
    required_listeners: list = field(default_factory=list)
    worker_triggers: dict = field(default_factory=dict)
    actor_owners: set = field(default_factory=set)
    conditional_actors: set = field(default_factory=set)
    private_phases: set = field(default_factory=set)
    static_refs: dict = field(default_factory=dict)
    area_aliases: set = field(default_factory=set)
    literal_handles: dict = field(default_factory=dict)
    unit_handles: dict = field(default_factory=dict)
    stock_members: dict = field(default_factory=dict)
    external_vision: dict = field(default_factory=dict)
    vision_grids: tuple = ()
    vision_recipes: dict = field(default_factory=dict)
    external_widgets: dict = field(default_factory=dict)
    external_clocks: set = field(default_factory=set)
    clock_ages: dict = field(default_factory=dict)
    external_triggers: dict = field(default_factory=dict)
    session_modes: dict = field(default_factory=dict)
    library_waits: dict = field(default_factory=dict)
    passive_layouts: dict = field(default_factory=dict)
    transparent_layouts: dict = field(default_factory=dict)
    library_graph: dict = field(default_factory=LibraryGraph)
    library_loops: dict = field(default_factory=dict)

    def visit(self, declaration, records, constants, prefix="", loops=(), stack=()):
        """Flatten nested records with the same keys and loops used for GUI values."""
        from .data_classes import resolve_type
        kind, name, dimensions, _ = declaration
        kind, dimensions = resolve_type(kind, dimensions, self.aliases)
        path = prefix + name
        for expr in dimensions:
            size = extent(expr, constants)
            if size is None:
                self.rows.append((path, "DynamicArray", list(loops)))
                return
            index = "i" + str(len(loops))
            path += f"[{index}]"
            loops += ((index, str(size)),)
        if kind in records and kind not in stack:
            for member in records[kind]:
                self.visit(
                    member, records, constants, path + ".", loops, stack + (kind,)
                )
        else:
            self.rows.append((path, kind, list(loops)))


def scan_scripts(root, exported, files, folder=None, dependencies=()):
    """Only bind reachable includes and GUI blocks present in the runnable export."""
    from .data_classes import aliases_for, guard_widgets, resolve_type
    sources = [exported, *files.values()]
    paths = ["MapScript.galaxy", *files]
    from .identities import identities
    result = ScriptState(aliases=aliases_for(sources), identities=identities(sources,folder))
    # Every closed-world proof needs include references, including maps
    # without any dialog or timer constructors.
    # Geometry is checked against the combined AST. A private layout
    # declared in one included source has no foreign writes unless another
    # translation unit also references its identifier.
    if files:
        from .startup_scope import scope
        scope(result, exported, files.values())
    # A proof from an included record is valid only when its root is
    # private to that translation unit, including references in the export.
    for body in files.values():
        if "null" in body and ("region" in body or "sound" in body):
            from ..frontend.recovery_ast import index
            for key, kind in index(body).get("resetOnlyMembers", ()):
                root_name = key.split(".", 1)[0].split("[", 1)[0]
                if root_name in result.private_include_names:
                    result.reset_members[key] = kind
    if folder is not None:
        from ..compiler.regions import placed_regions, placed_points, placed_region_names
        result.region_ids=placed_regions(folder)
        from ..compiler.regions import region_motion_ids
        result.motion_ids=region_motion_ids(sources,result.region_ids)
        result.region_names=placed_region_names(folder,result.region_ids)
        result.point_ids=placed_points(folder)
        result.unit_ids=placed_points(folder, "ObjectUnit")
    if any(any(t in src for t in ("transmissionsource", "wavetarget", "aifilter", "waveinfo", "ActorScopeFromUnit", "AIUnitGetWave")) for src in sources):
        from ..frontend.recovery_ast import index
        # Never combine local proofs when another file mentions the same handle.
        trees = [index(src) for src in sources]
        if all(not tree["errors"] for tree in trees):
            for i, tree in enumerate(trees):
                recipes = dict(tree["state"].get("literalHandles", ()))
                derived = dict(tree["state"].get("unitHandles", ()))
                if not recipes and not derived:
                    continue
                other = {token.text for j, src in enumerate(sources) if i!=j
                         for token in tokens(src) if token.kind=="name"}
                for name, owner in derived.items():
                    if name not in other and owner not in other:
                        result.unit_handles[name] = owner
                for name, recipe in recipes.items():
                    if name not in other and recipe.partition("(")[0] not in other and not ("Point(" in recipe and "Point" in other):
                        result.literal_handles[name] = recipe
    shape_definitions = None
    def shape_functions():
        nonlocal shape_definitions
        if shape_definitions is None:
            from .call_graph import functions
            shape_definitions = tuple(fn for text in sources for fn in functions(text))
        return shape_definitions

    shape_readers=None
    def proven_readers(needs):
        nonlocal shape_readers
        if not needs:
            return True
        if shape_readers is None:
            from .region_readers import map_readers
            shape_readers=map_readers(shape_functions())
        return shape_readers.issuperset(needs)

    if result.region_ids:
        from ..frontend.recovery_ast import index
        ids=set(result.region_ids)
        labels=set(result.region_names)
        shadow=any("RegionFromName" in text and any(f[2]=="RegionFromName" for f in index(text)["functions"])
                   for text in sources)
        for i,src in enumerate(sources):
            if "RegionFromId" not in src and "RegionFromName" not in src:
                continue
            tree=index(src)
            if tree["errors"]:
                continue
            for key,used,named,helpers,computed,needs,*policy in tree.get("placedOrigins",()):
                if not proven_readers(needs):
                    continue
                if not ids.issuperset(used) or ((named or computed) and (shadow or not labels or not labels.issuperset(named))):
                    continue
                names={key.split(".",1)[0].split("[",1)[0],*helpers}
                if not any(n in other for j,other in enumerate(sources) if i!=j for n in names):
                    if policy:
                        from .region_readers import scope_sources
                        if policy==["whole"] and scope_sources(shape_functions()):
                            result.scope_regions[key]=tuple(sorted(set(used)))
                        continue
                    result.placed_origins.add(key)
                    if computed:
                        result.warnings.append(f"RegionNameComputed\t{paths[i]}\t{key}\tComputed name. Snapshot validates the resulting placed ID or null.")
    union_names = {"RegionRect","RegionCircle","RegionAddRegion","Point"}
    union_owners = {j for j,body in enumerate(sources) if len(sources)>1 and any(
        t.text in union_names for t in tokens(body))}
    region_candidates=[]
    for i,src in enumerate(sources):
        if "RegionRect" not in src and "RegionCircle" not in src:
            continue
        from ..frontend.recovery_ast import index
        if "TriggerAddEventUnitRegion" in src:
            from ..frontend.recovery_ast import region_batches
            import json
            for owner, line, ops in region_batches(src):
                region_candidates.append(i)
                recipe = json.dumps(ops, ensure_ascii=True, separators=(",",":"))
                result.warnings.append(f"RegionBatch49\t{paths[i]}:{line}\t{owner}\t{recipe}")
        tree = index(src)
        if tree["errors"]:
            continue
        for key,kind,needs in tree.get("privateShapes",()):
            # A shape may be authored entirely inside one include. Its own
            # constructor calls are already verified by that file's AST.
            if kind.startswith("MixedRect49:"):
                from .mixed_regions import mixed_recipe
                recipe=mixed_recipe(key,kind,needs,result.region_ids,sources,i,proven_readers)
                if recipe:
                    result.mixed_regions[key]=recipe
                else:
                    from .mixed_regions import witnessed_recipe
                    proof = witnessed_recipe(key,kind,needs,result.region_ids,sources,i,proven_readers)
                    if proof:
                        result.rectangle_candidates[key]=proof
                continue
            if kind.startswith("Union49:") and union_owners - {i}:
                continue
            if not proven_readers(needs):
                continue
            root_name=key.split(".",1)[0].split("[",1)[0]
            if all(root_name not in other for j,other in enumerate(sources) if j!=i):
                result.private_shapes[key]=kind
    if any("RegionRect" in src or "RegionCircle" in src for src in sources):
        from ..frontend.recovery_ast import index
        # The editor wrapper can put InitMap and the startup assignments in
        # different translation units. Resolve ownership over the reachable
        # closure, including callers, shadowing and writes in other files.
        closure=index("\n".join(sources))
        anchors=() if closure["errors"] else closure.get("startupRegions",())
        if not closure["errors"] and closure.get("shapeFamilies"):
            from .region_readers import closed_families
            result.shape_families = closed_families(closure["shapeFamilies"], shape_functions(), proven_readers)
        if not closure["errors"] and closure.get("shapeArguments"):
            from .region_readers import forwarded_shapes
            shared = result.include_names - result.private_include_names
            for alias, form, writer, origins in forwarded_shapes(closure, shared, proven_readers):
                result.private_shapes.update(dict.fromkeys((*origins, alias), form))
                result.shape_inputs[alias] = "localcircle" if form == "RegionCircle" else "localrect"
                result.warnings.append(f"ShapeArgument50\tregion\t{alias}\t{form}\t{writer}\t{','.join(origins)}")
        result.startup_regions=tuple(sorted((key,recipe) for key,recipe,_ in anchors
            if key not in result.private_shapes
            and not any(s in key for s in ("UMSW_","uwRegionCursor","uwRecentRegionKey"))))
        result.mutable_geometry={key for key,_,isolated in anchors if not isolated}
        # Use the same caller universe as the owner proof. Looking only in the
        # entry file loses imported workers and misses writes in sibling files.
        if anchors:
            result.region_arguments = tuple(
                (slot, factory, tuple(targets))
                for slot, factory, targets in closure.get("regionArguments", ())
            )
    if any("DialogDestroy" in s or "DialogControlDestroy" in s for s in sources):
        guard_widgets(exported, files, result)
    if "c_invalidDialog" in exported or any("DialogDestroy" in s or "DialogControlDestroy" in s for s in sources):
        from .widget_lifetime import observe_widgets
        observe_widgets(exported, files, result)
    items = []
    for path, source in sorted(files.items()):
        local_declarations=list(declarations(source))
        items.extend(local_declarations)
        banks={name for kind,name,_,_ in local_declarations if kind=="bank"}
        if banks:
            from ..frontend.recovery_ast import index
            unused=set(index(source).get("unreferenced",()))
            for name in banks & unused:
                if name not in exported and all(name not in other for key,other in files.items() if key!=path):
                    result.unused_banks.add(name)
    # Local GUI libraries own their balances and progress even if they have no includes.
    prefixes=tuple("lib"+lib.get("Id")+"_" for lib in root.findall("Library")
                   if lib.get("Id") and lib.get("Id")!="A55E0401")
    if prefixes:
        for declaration in declarations(exported):
            kind,name,_,_=declaration
            if not name.startswith(prefixes):
                continue
            if kind in ("struct","const"):
                items.append(declaration)
            elif re.match(r"lib\w+_gv_",name):
                if kind=="bank":
                    result.warnings.append(f"ExternalBank\tbank\t{name}\tHandle only. Never rewind external files")
                else:
                    items.append(declaration)
    if folder is not None:
        from .external_state import external_state
        local = {item[1] for item in items}
        projected = []
        external = external_state(
            folder, exported, dependencies, result.warnings, result.timed_effects,
            result.private_phases, result.static_refs, result.stock_members, result.external_vision,
            result.external_widgets if not files else None, projected if not files else None,
            result.external_clocks if not files else None,
            result.external_triggers if not files else None,
            result.session_modes if not files else None,
            result.library_waits if not files else None,
            result.library_loops if not files else None,
            result.library_graph, result.transparent_layouts, result.passive_layouts,
            result.clock_ages if not files else None,
        )
        from ..compiler.region_aliases import prove
        prove(result, sources)
        result.area_aliases.difference_update(local)
        items.extend(d for d in external if d[1] not in local)
        for row in projected:
            if row[0].split(".", 1)[0] not in local:
                result.rows.append(row)
            else:
                result.stock_members.pop(row[0], None)
    nodes = root.findall("Element[@Type='CustomScript']")
    for lib in root.findall("Library"):
        if lib.get("Id")!="A55E0401":
            nodes.extend(lib.findall("Element[@Type='CustomScript']"))
    if nodes:
        exported_vars = {(t, n) for t, n, _, _ in declarations(exported)}
        for node in nodes:
            if node.find("Disabled") is not None:
                continue
            text = node.findtext("ScriptCode") or ""
            try:
                contents = list(declarations(text))
            except ValueError:
                result.warnings.append(
                    "Unsupported\tCustomScript\t"
                    + node.get("Id", "?")
                    + "\tIncomplete declaration block"
                )
                continue
            if (files and re.search(r'(?m)^\s*include\s+"', text)) or contents:
                result.scripts.add(node.get("Id"))
            items.extend(d for d in contents if (d[0], d[1]) in exported_vars and
                         not (d[1].startswith(prefixes) and (d[0] in ("const","struct") or "_gv_" in d[1])))
    constants = {}
    records = {}
    for kind, name, detail, value in items:
        if kind == "const":
            constants[name] = extent(value, constants)
            if name.startswith("lib") and constants[name] is not None:
                result.external_sizes[name] = constants[name]
        elif kind == "struct":
            records[name] = list(declarations(detail))
    for decl in items:
        kind, name, _, _ = decl
        if kind in ("struct", "const"):
            continue
        if name in result.roots:
            raise ValueError(f"Ambiguous script global {name}")
        result.roots.add(name)
        resolved, dimensions = resolve_type(kind, decl[2], result.aliases)
        if resolved == "trigger" and not dimensions:
            result.handles.add(name)
        result.visit(decl, records, constants)
    if result.roots:
        # Reuse the GUI handle inference on an analysis-only copy. Code, comments,
        # literals and the actual names in both the editor and export stay intact.
        roots = sorted(result.roots)
        names = {n: f"gv_UMSShadow{j}" for j, n in enumerate(roots)}
        mask = clean("\n".join([exported, *files.values()]))
        marked = re.sub(r"(?<!\.)\b\w+\b", lambda m: names.get(m[0], m[0]), mask)
        for key, hint in discover(marked.replace('UMSL47_Dialog','Dialog')).items():
            match = re.match(r"gv_UMSShadow(\d+)\b", key)
            if match:
                result.hints[roots[int(match[1])] + key[match.end() :]] = hint
    # The stamped LastCreated expression now returns an int. Preserve the
    # semantic handle type proven before instrumentation for every consumer.
    if region_candidates:
        from ..compiler.region_batches import discover_batches
        discover_batches(result, sources, region_candidates)
    if any("TriggerAddEventUnitRegion" in src for src in sources):
        from ..compiler.local_listeners import discover as discover_locals
        discover_locals(result, sources)
    if result.startup_regions:
        from ..compiler.union_listeners import discover as discover_unions
        discover_unions(result, sources, proven_readers)
    for key in (*result.anonymous_widgets, *result.borrowed_controls):
        result.hints[key] = "Control"
    for field in result.direct_claims:
        result.hints[field] = result.observed_widgets[field]
    for field, (_, _, members) in result.scalar_widgets.items():
        for key in (field,*members):
            result.hints[key] = result.observed_widgets[key]
    return result


def after_scripts(root, ids):
    """Find the last owning root item even for scripts inside GUI folders."""
    if not ids:
        return 0
    categories = {n.get("Id"): n for n in root.findall("Element[@Type='Category']")}

    def contains(item, seen):
        uid = item.get("Id")
        if item.get("Type") == "CustomScript":
            return uid in ids
        if item.get("Type") == "Category" and uid in categories and uid not in seen:
            return any(
                contains(child, seen | {uid})
                for child in categories[uid].findall("Item")
            )
        return False

    return max(
        (i + 1 for i, item in enumerate(root.find("Root")) if contains(item, set())),
        default=0,
    )
