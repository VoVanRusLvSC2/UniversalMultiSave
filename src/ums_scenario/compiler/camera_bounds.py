"""Capture dynamic bounds once at executable Recovery AST call sites."""
import re
from ..frontend.recovery_ast import call_sites, index
from ..templates import galaxy


def observe(code, runtime, files):
    units = [code, runtime, *files.values()]
    if not any("CameraSetBounds" in src for src in units):
        return code, runtime, 0
    # Native-only declarations must precede all included callers.
    anchor = re.search(r'(?m)^[ \t]*include\s+"TriggerLibs/NativeLib"[ \t]*\r?$', code)
    if not anchor or "include " in code[:anchor.start()]:
        return code, runtime, 0
    output = []
    count = 0
    for src in units:
        if "UMS49_Camera" in src or "ums49Camera" in src:
            return code, runtime, 0
        if "CameraSetBounds" not in src:
            output.append(src)
            continue
        tree = index(src)
        if tree["errors"] or any(fn[2]=="CameraSetBounds" for fn in tree["functions"]):
            return code, runtime, 0
        sites = call_sites(src, {"CameraSetBounds"})
        if sites is None:
            return code, runtime, 0
        count += len(sites)
        for start, _, name in sorted(sites, reverse=True):
            if not src.startswith(name, start):
                return code, runtime, 0
            src = src[:start]+"UMS49_"+src[start:]
        output.append(src)
    if not count:
        return code, runtime, 0
    head = output[0]
    split = anchor.end()
    head = head[:split]+"\n"+galaxy("CameraBounds49")+head[split:]
    files.update(zip(tuple(files), output[2:]))
    return head, output[1], count
