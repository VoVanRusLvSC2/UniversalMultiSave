"""Atomic image rows. One parent projection owns every layer of every slot."""
from collections import defaultdict
from typing import NamedTuple

from ..parser.lexer import tokens
from .control_plan import ControlPlan


class LayerSlots(NamedTuple):
    # Store source order as well as coordinates. Sorting by field name
    # changes which sprite receives an overlapping pixel.
    columns: tuple
    order: tuple

    def valid(self, dimensions, high):
        if not dimensions or high > int(dimensions[0][1]):
            return False
        if self.columns == (None,):
            return len(dimensions) == 1
        return len(dimensions) == 2 and max(self.columns) < int(dimensions[1][1])

    def predicate(self, low, high):
        expr = f"i0>={low} && i0<{high}"
        if self.columns != (None,):
            expr += " && (" + " || ".join(f"i1=={j}" for j in self.columns) + ")"
        return expr


def layered_rows(tree, families, candidates, observed, counts, result, repairs):
    from .globals import extent
    from .object_registry import ObjectRegistry
    from .registered_effects import isolated_effects, isolated_windows
    from .scalar_widgets import _integer_leaves, _project

    facts = tree["widgets"]
    registry = ObjectRegistry(facts)
    pointers = {}
    effects = isolated_effects(facts, [], pointers)
    windows = isolated_windows(facts, [])
    dimensions = dict(_integer_leaves(tree, candidates))
    constants = {n: int(v) for n, v in tree["intConstants"]
                 if v.isascii() and v.isdecimal() and len(v) < 10}
    for owner, prefix, low, high, rows in families:
        if (owner in result and result[owner][2] or owner not in windows or owner not in dimensions or dimensions[owner]
                or counts[owner] != 1 or observed[owner] != "Dialog" or owner.split(".")[0] == "i0"
                or not rows or not 0 <= low < high <= 512):
            continue
        columns = defaultdict(list)
        order = defaultdict(list)
        calls, writers, locals_, types = [], [], [], {}
        for ordinal, row in enumerate(rows):
            col = row["column"]
            field = row["name"] + ("[]" if col is None else "[][]")
            if col in columns[field] or field not in dimensions or row["name"].split(".")[0] == "i0":
                break
            if types.setdefault(field, row["kind"]) != row["kind"]:
                break
            columns[field].append(col)
            order[field].append(ordinal)
            writers.append(field)
            target = row["name"] + "[i0]" + ("" if col is None else f"[{col}]")
            args = [owner]
            for arg in row["args"]:
                if isinstance(arg, str):
                    args.append(arg)
                    continue
                variable = f"umsLayerTexture{ordinal}"
                locals_.append(f"string {variable};")
                for index, value in enumerate(arg["values"], low):
                    calls.append(f"if (i0=={index}) {{ {variable}={value}; }}")
                args.append(variable)
            factory = "libNtve_gf_CreateDialogItem" + row["kind"]
            calls.append(f"{factory}({', '.join(args)}); {target}=DialogControlLastCreated();")
        else:
            if not registry.private_family(owner, columns, publications={n: len(v) for n, v in columns.items()}):
                continue
            group = {}
            for field, coords in columns.items():
                if (field in result or field in repairs or field not in effects
                        or observed.get(field) != "Control" or counts[field] != len(coords)):
                    break
                native, _, _ = effects[field]
                if native != "c_triggerControlType" + types[field] or field not in registry.effects:
                    break
                profile = ControlPlan.from_effects(field, native, registry.effects[field])
                if (profile.escapes or (profile.events and field not in pointers)
                        or profile.missing(profile.operations())
                        or "DialogControlDestroy" in profile.writes):
                    break
                dims = [(None, extent([t.text for t in tokens(d)], constants) or 0)
                        for d in dimensions[field]]
                slots = LayerSlots(tuple(coords), tuple(order[field]))
                if not slots.valid(dims, high):
                    break
                group[field] = (owner, low, high, slots)
            else:
                body = "\n        ".join(calls)
                code = (f"    int i0; {' '.join(locals_)}\n    {prefix}\n    for(i0={low}; i0<{high}; i0+=1){{"
                        f"\n        {body}\n    }}")
                body = _project(code, [owner, *writers], bounded_loop=True, layered=True)
                if body:
                    result[owner] = ("", body, tuple(group))
                    repairs.update(group)
