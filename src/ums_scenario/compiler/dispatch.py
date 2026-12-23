"""Encode typed multidimensional trigger aliases without registering duplicates."""

from math import prod

from ..presentation import binding_key
from ..templates import galaxy


def extract(rows, source, report, fixed=()):
    from ..frontend.recovery_ast import index
    tree = index(source)
    if tree["errors"]:
        return []
    tables = dict(tree["state"].get("dispatch", ()))
    owners = {name for name, kind, dims in rows if kind=="trigger" and not dims}
    found = []
    for path, kind, dims in rows.copy():
        base, dot, member = path.partition(".")
        root = base.split("[")[0] + dot + member
        if kind!="trigger" or root not in tables:
            continue
        if not dims and not any(line.startswith(f"Partial\ttrigger\t{path}\tLive registered trigger.") for line in report):
            continue
        targets = tables[root]
        if (not dims or dot) and not set(targets).issubset(fixed):
            continue
        if not set(targets) <= owners:
            continue
        sizes = tuple(int(size) for _, size in dims)
        found.append((root, sizes, targets))
        rows.remove((path,kind,dims))
        report[:] = [row for row in report if not row.startswith(f"Partial\ttrigger\t{path}\t")]
        report.append(f"DispatchArray\ttrigger\t{path}\t{prod(sizes)} slots, {len(targets)} AST targets, explicit nulls")
    return found


def emit(table):
    root, sizes, targets = table
    key = binding_key(root,"dispatch")
    fn = "UMSD_" + key
    base, dot, member = root.partition(".")
    value = base + "".join(f"[(uxPos/{prod(sizes[i+1:])})%{size}]" for i,size in enumerate(sizes)) + dot + member
    prefix = "ux"
    while any(v.startswith(prefix) for v in [root, *targets]):
        prefix += "x"
    code = galaxy("Dispatch").replace("ux",prefix)
    value = value.replace("uxPos/", prefix+"Pos/")
    parts = {
        "fn": fn, "key": key, "count": str(prod(sizes)), "last": str(prod(sizes)-1),
        "value": value,
        "encode": "\n".join(f"    if ({prefix}Value=={t}) {{ return {i}; }}" for i,t in enumerate(targets,1)),
        "decode": "\n".join(f"    if ({prefix}Id=={i}) {{ return {t}; }}" for i,t in enumerate(targets,1)),
    }
    for k,v in parts.items():
        code = code.replace("@"+k, v)
    return code


def call(table, phase):
    root = table[0]
    fn = "UMSD_" + binding_key(root,"dispatch")
    stop = "return false;" if phase==1 else "return;"
    channel = "UMS.VerifyError" if phase==2 else "UMS.Block"
    return f'    if (!{fn}({phase})) {{ DataTableSetString(true,"{channel}","Invalid trigger table {root}"); {stop} }}'
