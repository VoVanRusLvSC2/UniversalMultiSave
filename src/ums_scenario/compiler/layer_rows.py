"""Emit one ordered constructor per parent. Individual cells restore state only."""
from ..analysis.layer_rows import LayerSlots
from ..presentation import binding_key
from ..templates import galaxy


def layer_groups(children):
    for path, (parent, low, high, slots) in children.items():
        if isinstance(slots, LayerSlots):
            yield path, parent, low, high, slots


def describe(path, parent, low, high, slots):
    if not isinstance(slots, LayerSlots):
        return f"LoopRepair50\tControl\t{path}\t{parent}\t{low}\t{high}"
    order = ",".join(f"{seq}:{col if col is not None else '-'}"
                     for seq, col in zip(slots.order, slots.columns))
    return f"LayerRow50\tControl\t{path}\t{parent}\t{low}\t{high}\t{order}"


def membership(parent, low, high, slots):
    if isinstance(slots, LayerSlots):
        return (galaxy("LayerCheck50").replace("@inRange", slots.predicate(low, high))
                .replace("@parent", binding_key(parent, "Dialog")))
    return galaxy("LoopRange50").replace("@low", str(low)).replace("@high", str(high))


def guards(children):
    groups = {}
    for path, parent, low, high, slots in layer_groups(children):
        key = binding_key(path, "Control")
        group = groups.setdefault((parent, low, high), {})
        for j, col in zip(slots.order, slots.columns):
            slot = f'"{key}"+"_"+IntToString(i0)'
            target = path
            if col is not None:
                slot += f'+"_"+IntToString({col})'
                target = path.replace("[i1]", f"[{col}]")
            group[j] = (f"if (!UMSL47_Owns({slot},true,{target}) || "
                        f"!UMSL47_ChildLive({target},{parent})) {{ return false; }}")
    for (owner, low, high), ops in groups.items():
        yield (galaxy("LayerRow50").replace("@id", binding_key(owner, "Dialog"))
               .replace("@low", str(low)).replace("@high", str(high))
               .replace("@checks", "\n        ".join(ops[i] for i in range(len(ops)))))


def guard_window(children, parent, save, code):
    if any(owner == parent for _, owner, *_ in layer_groups(children)):
        prefix = galaxy("LayerCapture50" if save else "LayerRestore50")
        return prefix.replace("@id", binding_key(parent, "Dialog")) + code
    return code


def borrowed_guard(path, low, high):
    key = binding_key(path, "Control")
    return (galaxy("BorrowedWindow50").replace("@child", path)
            .replace("@slot", f'"{key}"+"_"+IntToString(i0)')
            .replace("@low", str(low)).replace("@high", str(high)))
