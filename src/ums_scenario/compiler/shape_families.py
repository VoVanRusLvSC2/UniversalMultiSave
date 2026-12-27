"""Plan identity snapshots for closed sets of interchangeable region cells."""

from ..source import shape

MAX_CELLS = 256


def bind(families, rows, report, candidates, geometries):
    # Save, preflight and restore use declaration order. Allocate non-overlapping
    # spans so that unrelated families can be interleaved in any of the passes.
    base = 0
    for constructor, paths in families:
        members = [(name, loops) for name, kind, loops in rows
                   if kind == "region" and shape(name) in paths]
        if sorted(shape(name) for name, _ in members) != sorted(paths):
            continue
        if any(name not in candidates or name in geometries or len(loops) != 1
               or loops[0][0] != "i0" or not str(loops[0][1]).isdecimal()
               for name, loops in members):
            continue
        widths = [int(loops[0][1]) for _, loops in members]
        end = base + sum(widths)
        if min(widths) < 1 or end > MAX_CELLS:
            continue
        offset = base
        for (name, _), width in zip(members, widths):
            recipe = f"{constructor}:{base}:{offset}:{width}:{end}"
            geometries[name] = "Family50:" + recipe
            report[candidates[name]] = (f"Supported\tregion\t{name}\tClosed {constructor} family. "
                                        "Identity, null, bounds and alias targets checked.")
            report.append(f"ShapeFamily50\tregion\t{name}\t{recipe}")
            offset += width
        base = end
    return base


def arguments(recipe):
    _, constructor, base, offset, _, end = recipe.split(":")
    circle = str(constructor == "RegionCircle").lower()
    return f"{base},{offset}+i0,{end},{circle}"
