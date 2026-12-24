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


def factories(source, shared, rows, report):
    if not shared:
        return {}
    dimensions = {path: int(loops[0][1]) for path, _, loops in rows if path in shared}
    recipes = {}
    for name, info in index(source)["sharedFactories"]:
        path = name + "[i0]"
        parent = info["parent"]
        if path not in shared or (parent and parent + "[i0]" not in recipes):
            continue
        key = binding_key(path, shared[path])
        ctor = info["create"]
        args = list(info["arguments"])
        scan = verify = dependency = ""
        if parent:
            parent_path = parent + "[i0]"
            parent_key = binding_key(parent_path, "Dialog")
            scan = galaxy("SharedUIParent").replace("@count", str(dimensions[parent_path])).replace("@handle", parent)
            verify = galaxy("SharedUIVerify")
            dependency = f' || (mask>0 && UMS_LoadInt("{parent_key}Slots47")<=1)'
            ctor = "UMSX_" + ctor
            args.insert(0, "owner")
        setters = []
        for method, params in info["setters"]:
            method = ("UMSX_" if parent and method != "DialogControlSelectItem" else "") + method
            setters.append(f"        {method}(id,{','.join(params)});")
        body = (galaxy("SharedUIFactory").replace("@key", key).replace("@parent", scan.rstrip())
                .replace("@verify", verify.rstrip()).replace("@setters", "\n".join(setters))
                .replace("@create", f"{ctor}({','.join(args)})"))
        before = info.get("before", [])
        if before:
            labels = "".join(galaxy("SharedUILabel").replace("@args", ",".join(args)) for args in before)
            body += galaxy("SharedUILabels").replace("@key", key).replace("@labels", labels.rstrip())
            report.append(f"SharedLabels\tControl\t{path}\t{len(before)}")
        recipes[path] = (body, dependency, len(before))
        for i, line in enumerate(report):
            if line.startswith(f"SharedUI\t{shared[path]}\t{path}\t"):
                report[i] = line.replace("Requires live handle.", "Static constructor available.")
        report.append(f"SharedFactory\t{shared[path]}\t{path}\t{parent or '-'}\t{ctor}")
    return recipes


def transfer(path, kind, loops, action, track, factories=None):
    if action == "Restore":
        return ""
    size = int(loops[0][1])
    handle = path.removesuffix("[i0]")
    template = "" if action == "Refresh" else galaxy("SharedUI" + action)
    if factories and path in factories:
        if action == "Check":
            template = galaxy("SharedUIFactoryCheck").replace("@dependency", factories[path][1])
        if action == "Prepare":
            head, tail = template.split("\n", 1)
            before = galaxy("SharedUIDecorate") if factories[path][2] else ""
            bind = galaxy("SharedUIWindow" if kind == "Dialog" else "SharedUIBind")
            template = head + "\n" + before + bind + tail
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
