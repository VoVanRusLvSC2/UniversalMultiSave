"""Plan generation-checked indexed families from Recovery constructor sites."""
from collections import defaultdict

from ..source import shape


def indexed_families(rows, observed, scripts, report):
    """Emit a family only if all its expected fields reached the bank layout.

    An unresolvable dimension or a conflicting UI type can remove a child
    after the frontend already registered its slot. Rebuilding the parent
    alone would leave an empty window and discard the current controls.
    """
    plans = scripts.widget_recipes
    slots = {shape(path): (path, kind, dims) for path, kind, dims in rows if path in observed}
    incomplete = set()
    for key, (parent, _) in plans.items():
        owner = parent or key
        if (owner not in slots or owner not in plans or slots[owner][1] != "Dialog"
                or key not in slots or slots[key][1] != ("Control" if parent else "Dialog")
                or slots[key][2] != slots[owner][2]):
            incomplete.add(owner)
            report.append(f"IncompleteWidget48\t{owner}\t{key}\tMissing or incompatible UI slot")
    rebuild = {}
    for key, (path, kind, _) in slots.items():
        if key not in plans:
            continue
        parent, recipe = plans[key]
        if (parent or key) in incomplete:
            continue
        if key in scripts.anonymous_widgets:
            owner, creator, line = scripts.anonymous_widgets[key]
            report.append(f"AnonymousWidget48\t{path}\t{owner}\t{creator}\tline {line}")
        rebuild[path] = (slots[parent][0] if parent else "", recipe)
        report.append(f"WidgetFactory\t{kind}\t{path}\tAST creation and generation-checked retirement of owned slots.\t{recipe[0]}")
    return rebuild


def manifest(rebuild):
    # Reordering siblings can change hit testing and rendering. Moving an
    # entire family in the source without changing that order is harmless.
    return [(path, parent, fn, args) for path, (parent, (fn, args, _)) in
            sorted(rebuild.items(), key=lambda entry: (entry[1][0], entry[1][1][2]))]


def order_families(rows, rebuild):
    """Keep other fields in place. Order sibling slots by construction site."""
    result = list(rows)
    positions = defaultdict(list)
    for i, (path, _, _) in enumerate(result):
        if path in rebuild and rebuild[path][0]:
            positions[rebuild[path][0]].append(i)
    for group in positions.values():
        siblings = sorted((result[i] for i in group), key=lambda row: rebuild[row[0]][1][2])
        for i, sibling in zip(group, siblings):
            result[i] = sibling
    return result


def needs_artwork(rebuild):
    return any("@artwork" in args for _, (_, args, _) in rebuild.values())


def parameters(recipe):
    fn, args, _ = recipe
    bindings = {"@offsetX": 'UMS_LoadInt(k+"surfx")',
                "@offsetY": 'UMS_LoadInt(k+"surfy")',
                "@artwork": "UMSL48_Artwork(k)",
                "@caption": "UMSL48_Caption(k)",
                "@tint": "UMSL48_Tint(k)"}
    return fn, ",".join(bindings.get(arg, arg) for arg in args)


def validate_snapshot(recipe, *, require_image=False):
    _, args, _ = recipe
    tests = []
    if require_image or "@artwork" in args:
        tests.append("!UMSL48_HasArtwork(k)")
    if "@caption" in args:
        tests.append("!UMSL48_HasCaption(k)")
    if "@tint" in args:
        tests.append("!UMSL48_HasTint(k)")
    if "@offsetX" in args or "@offsetY" in args:
        tests.append("!UMSL48_HasOffsets(k)")
    if not tests:
        return ""
    return ('if (UMS_LoadInt(k+"Slot47")==2 && (' + " || ".join(tests) +
            ')) { DataTableSetString(true,"UMS.Block","Missing UI constructor data "+k); return false; }')


def order_delayed(rows, factories, groups):
    """Permute only participating slots, leaving other UI dependencies in place."""
    result = list(rows)
    positions = {path: i for i, (path, kind, _) in enumerate(rows)
                 if kind == "Control" and path in factories}
    for group in groups:
        if not all(path in positions for path in group):
            continue
        indices = [positions[path] for path in group]
        for dst, src in zip(sorted(indices), indices):
            result[dst] = rows[src]
    return result


def indexed_siblings(rows, rebuild):
    """Mark the first and last passes over each multi-child window array."""
    groups = defaultdict(list)
    for path, kind, _ in rows:
        if kind == "Control" and path in rebuild:
            groups[rebuild[path][0]].append(path)
    return {path: (path == group[0], path == group[-1])
            for group in groups.values() if len(group) > 1 for path in group}


def repair_indexed(bounds, owner_slot, recipe, create):
    """Share a transient marker across sibling loops at identical indices."""
    from ..templates import galaxy

    first, last = bounds
    marker = '"UMS49.repair."+' + owner_slot
    dirty = f"DataTableValueExists(true,{marker})"
    clear = f"if ({dirty}) {{ DataTableValueRemove(true,{marker}); }}"
    # Clear stale markers on entry as well, even after an interrupted load.
    prefix = clear if first else galaxy("SiblingRepair49").replace("@dirty", dirty)
    if last:
        recipe += "\n" + clear
    else:
        create += (f" if (UMSL47_Owns(k,true,@field) && @verified) {{ "
                   f"DataTableSetBool(true,{marker},true); }} else {{ {clear} }}")
    return prefix + "\n" + recipe.replace("@create", create)
