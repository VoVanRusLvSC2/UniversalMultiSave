"""Qualify variable-based unit subscriptions only after field selection."""
import hashlib
import re

from ..source import shape
from ..templates import galaxy


def resolve(rows, pending, report, fixed):
    units = {}
    for path, kind, dims in rows:
        if kind == "unit":
            units.setdefault(shape(path), []).append((path, dims))
    targets = {}
    for trigger, (position, callback, events, paths) in pending.items():
        resolved = {}
        for path in paths:
            candidates = units.get(shape(path), ())
            if len(candidates) != 1:
                break
            field, dims = candidates[0]
            indexes = re.findall(r"\[([0-9]+)\]", path)
            if len(indexes) != len(dims) or any(
                len(i) > 10 or int(i) >= int(limit)
                for i, (_, limit) in zip(indexes, dims)
            ):
                break
            key = "A" + hashlib.sha256((field+"unit").encode()).hexdigest()[:16]
            resolved[path] = key + "".join("_"+i for i in indexes)
        else:
            targets.update(resolved)
            fixed[trigger] = callback
            report[position] = (
                f"Supported\ttrigger\t{trigger}\tStartup {callback}, {', '.join(events)}. "
                f"Native variable lookup and live unit slot checked for {', '.join(paths)}. "
                "Event delivery requires game verification"
            )
            continue
        report[position] += f". Unresolved variable unit binding {path}"
    return targets


def emit(targets, saving):
    template = galaxy("CheckEventUnit" + ("Save" if saving else "Restore"))
    for path, key in sorted(targets.items()):
        yield template.replace("@path", path).replace("@key", key)
