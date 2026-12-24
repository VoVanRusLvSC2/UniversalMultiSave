"""Fold proven group-wide UI references into one per-player property record."""
from textwrap import indent

from ..frontend.recovery_ast import index
from ..presentation import binding_key
from ..templates import galaxy


def bindings(source, rows, scripts, excluded, report):
    if "PlayerGroupNextPlayer" not in source:
        return {}
    tree = index(source)
    if tree["errors"]:
        return {}
    seen = dict(tree["sharedUI"])
    shared = {}
    for path, kind, loops in rows:
        root = path.removesuffix("[i0]")
        if (root not in seen or root in scripts.include_names or path in excluded
                or len(loops) != 1 or kind != seen[root][0] or not str(loops[0][1]).isdigit()
                or not 2 <= int(loops[0][1]) <= 30):
            continue
        shared[path] = kind
        report.append(f"SharedUI\t{kind}\t{path}\tOne property record, slot mask and per-seat flags. "
                      f"Single group assignment at line {seen[root][1]}. Requires live handle.")
    return shared


def transfer(path, kind, loops, action, track):
    if action == "Restore":
        return ""
    size = int(loops[0][1])
    handle = path.removesuffix("[i0]")
    template = "" if action == "Refresh" else galaxy("SharedUI" + action)
    if action == "Refresh":
        template = galaxy("RefreshUI").replace("@field", "p").replace(
            "@track", " UMSW_Track(k,p);" if track and kind == "Control" else "")
        template = indent(template, "    ")
    body = (galaxy("SharedUIScan") + "\n" + template).replace(
        "@key", binding_key(path, kind)).replace("@root", handle).replace(
        "@size", str(size)).replace("@limit", str(1 << size)).replace(
        "@kind", kind).replace("@prefix", "Control" if kind == "Control" else "").replace(
        "@error", "UMS.VerifyError" if action == "Prepare" else "UMS.Block").replace(
        "@capture", "if (p>0) { UMSX_Control(k,p,true); }" if kind == "Control" else "").replace(
        "@apply", "UMSX_Control(k,p,false);" if kind == "Control" else "").rstrip()
    return body.replace("return;", "return false;") if action == "Check" else body
