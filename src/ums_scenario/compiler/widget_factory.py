"""Plan generation-checked indexed families from Recovery constructor sites."""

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


def needs_artwork(rebuild):
    return any("@artwork" in args for _, (_, args, _) in rebuild.values())
