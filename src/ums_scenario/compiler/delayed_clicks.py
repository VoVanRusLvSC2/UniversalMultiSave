"""Bind comparison-only click cursors after the control layout has drained."""
from collections import Counter
import re

from ..frontend.recovery_ast import index
from ..presentation import binding_key
from ..templates import galaxy


def collect(source, rows, triggers, includes, report):
    tree = index(source)
    facts = tree.get("widgets") or {}
    listeners = Counter(facts.get("clicks", [[], []])[0])
    owners = {fn: handle for handle, fn in triggers.items() if listeners[handle] == 1}
    controls = {path: dims for path, kind, dims in rows if kind == "Control"}
    records = set(tree.get("wholeRecords", ()))
    result = {}
    for field, writer, reader, local, targets in facts.get("delayedClicks", ()):
        if field not in controls or writer not in owners or controls[field]:
            continue
        if any(s.split(".")[0].split("[")[0] in includes or ("." in s and s.split(".")[0] in records)
               for s in [field, *targets]):
            continue
        if len(set(targets)) != len(targets) or field in targets:
            continue
        for target in targets:
            path = re.sub(r"\[\d+\]$", "[i0]", target)
            if path not in controls:
                break
            if target != path and (len(controls[path]) != 1 or
                    int(target.split("[")[1][:-1]) >= int(controls[path][0][1])):
                break
        else:
            result[field] = tuple(targets)
            report.append("\t".join(("DelayedClick49", "Control", field, owners[writer], writer,
                                     reader, local, ",".join(targets))))
    return result


def emit(lines, checks, readback, routes):
    for field, targets in sorted(routes.items()):
        key = binding_key(field, "Control")
        matches, resolve = [], []
        for i, target in enumerate(targets):
            bit = 1 << i
            matches.append(f"    if (value=={target}) {{ bits+={bit}; }}")
            resolve.append(f"    if ((bits&{bit})!=0) {{ value={target}; }}")
        lines.append(galaxy("ClickRecord49").replace("@key", key).replace("@field", field)
                     .replace("@limit", str(1 << len(targets))).replace("@matches", "\n".join(matches))
                     .replace("@resolve", "\n".join(resolve)))
        checks.append(f"    if (!UMSF49_Choice{key}(true)) {{ return false; }}")
        readback.append(f"    if (!UMSF49_Choice{key}(false)) {{ return false; }}")
