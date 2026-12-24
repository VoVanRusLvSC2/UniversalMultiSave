"""Plan generation-checked indexed families from Recovery constructor sites."""
from collections import defaultdict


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
                "@artwork": "UMSL48_Artwork(k)"}
    return fn, ",".join(bindings.get(arg, arg) for arg in args)


def validate_snapshot(recipe):
    _, args, _ = recipe
    tests = []
    if "@artwork" in args:
        tests.append("!UMSL48_HasArtwork(k)")
    if "@offsetX" in args or "@offsetY" in args:
        tests.append("!UMSL48_HasOffsets(k)")
    if not tests:
        return ""
    return ('if (UMS_LoadInt(k+"Slot47")==2 && (' + " || ".join(tests) +
            ')) { DataTableSetString(true,"UMS.Block","Missing UI constructor data "+k); return false; }')
