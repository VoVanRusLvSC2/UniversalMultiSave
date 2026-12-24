"""Rebind single-writer copies only after their canonical controls exist."""
import re

from ..presentation import binding_key
from ..templates import galaxy


def filter_families(copies, rows, private, children, includes, shared, candidates):
    available = {name for name, kind, dims in rows if kind == "Control" and not dims}
    for dest, src in list(copies.items()):
        parent = children.get(src, (None,))[0]
        if (parent not in private or src not in candidates or
                any(k not in available or k in includes or k in shared or
                    re.fullmatch(r"k|mask|p|i[0-9]+|slot[0-9]+", k) for k in (dest,src))):
            private.pop(parent, None)
            del copies[dest]


def render(action, dest, src):
    return (galaxy("ControlCopy"+action).replace("@key",binding_key(dest,"Control"))
            .replace("@canonical",binding_key(src,"Control"))
            .replace("@dest",dest).replace("@src",src).rstrip())


def certify(copies, staged, signature, report, checks):
    for dest, src in list(copies.items()):
        if src not in staged:
            del copies[dest]
            continue
        checks.append(render("Check",dest,src))
        for i, row in enumerate(report):
            if row.startswith("Partial\tControl\t"+dest+"\t"):
                report[i]=f"Supported\tControl\t{dest}\tPrivate control copy of {src}. Absent and bound states checked."
    return (signature,"control-copies48",sorted(copies.items())) if copies else signature


def emit(copies, action):
    if action in ("Save","Prepare"):
        for dest, src in sorted(copies.items()):
            yield render(action,dest,src)
