"""Join Recovery use sets with independently proven window and control factories."""
from ..frontend.recovery_ast import index


def bind(source, report, raw, links, displaced, includes):
    split = {r.split("\t")[2] for r in report if r.startswith("SplitChild48\tControl\t")}
    if not split:
        return {}
    result = {}
    for path, kind, writes in index(source)["widgets"].get("decorations", ()):
        if path not in split or path in displaced or path in includes or links[path] in includes:
            continue
        if raw.get(path) != "c_triggerControlType" + kind:
            continue
        result[path] = kind
        effects = ",".join(writes) or "constructor"
        report.append(f"Decoration49\tControl\t{path}\t{links[path]}\t{kind}\t{effects}")
    return result


def describe(report, profiles):
    for i, line in enumerate(report):
        parts = line.split("\t", 3)
        if len(parts) != 4 or parts[:2] != ["Partial", "Control"]:
            continue
        path = parts[2]
        if path in profiles:
            detail = "Image, tint, tiling and blend journal" if profiles[path] == "Image" else "Localized caption journal presence"
            report[i] = (f"Supported\tControl\t{path}\tStock decoration with separate window and child factories. "
                         f"{detail}, per-seat flags, geometry and owner checked. No direct event bindings.")


def verify(words, ends, rows, raw, split):
    """Match both guards to the exact bank key and the final control expression."""
    from ..presentation import binding_key
    guards = {}
    supported = {r.split("\t")[2] for r in rows if r.startswith("Supported\tControl\t")
                 and "\tStock decoration with separate window" in r}
    for row in rows:
        if not row.startswith("Decoration49\t"):
            continue
        _, role, child, parent, kind, effects = row.split("\t")
        key = '"' + binding_key(child, role) + '"'
        native = "c_triggerControlType" + kind
        if (role != "Control" or kind not in {"Image", "Label"} or child not in supported
                or key in guards or raw.get(key) != (child, parent, native) or split.get(child) != parent):
            raise ValueError(f"Unproven decoration {child}")
        supported.remove(child)
        guards[key] = (child, parent, native)
    if supported:
        raise ValueError("Missing decoration evidence")
    if not guards:
        return
    pending = {(phase, k) for k in guards for phase in ("UMS_AutoCheckFields", "UMSX_Prepare")}
    for i, phase in enumerate(words):
        if phase not in {"UMS_AutoCheckFields", "UMSX_Prepare"} or words[i+1:i+2] != ["("]:
            continue
        start = ends[i+1]+1
        if words[start] != "{":
            continue
        key = None
        for j in range(start+1, ends[start]):
            if words[j-1] == "=" and words[j].startswith('"A'):
                key = words[j]
            if words[j] != "UMSF49_Decoration":
                continue
            if (phase, key) not in pending:
                raise ValueError("Unexpected decoration guard")
            child, parent, native = guards[key]
            args = f"k,0,0,{native},true" if phase == "UMS_AutoCheckFields" else f"k,{child},{parent},{native},false"
            if "".join(words[j+2:ends[j+1]]) != args or words[j-1] != "!":
                raise ValueError(f"Wrong decoration guard for {child}")
            pending.remove((phase, key))
    if pending:
        raise ValueError("Missing decoration guard")
