"""Watch opaque trigger registrations without re-evaluating the callback expression."""

import re
import xml.etree.ElementTree as ET

from ..frontend.recovery_ast import trigger_sites
from bisect import bisect_left
from ..source import block
from ..templates import galaxy
from .frames import CAPACITY

WATCH_ID = "AB17D001"


def _edits(parsed, unstable, definitions):
    rows, local = parsed
    for at, name, literal in rows:
        if name in definitions or name in local:
            continue
        if name == "TriggerDestroy":
            yield at, name, "UMSW_WatchDestroy"
        elif literal is None or literal in unstable:
            yield at, name, "UMSW_WatchCreate"


def instrument_dynamic(root, code, files, unstable, report):
    """Keep local, XML and exported map calls in sync. Skip embedded libraries."""
    start = code.find(
        "// Global Structures", max(0, code.find("void libA55E0401_InitLib ("))
    )
    start = max(start, 0)
    tail = code[start:]
    sources = {"MapScript.galaxy": tail, **(files or {})}
    parsed = {path: trigger_sites(text) for path, text in sources.items()}
    definitions = {name for _, funcs in parsed.values() for name in funcs}
    sites = []
    for path, tree in parsed.items():
        lines = None
        for at, name, _ in _edits(tree, unstable, definitions):
            if name == "TriggerCreate":
                if lines is None:
                    lines = [i for i, c in enumerate(sources[path]) if c == "\n"]
                line = bisect_left(lines, at) + 1
                if path == "MapScript.galaxy":
                    line += code.count("\n", 0, start)
                sites.append((path, line))
    if not sites:
        return code, False
    if root.find(f"Element[@Id='{WATCH_ID}']") is not None:
        raise ValueError("Dynamic trigger guard ID collision")

    def rewrite(text, tree=None):
        edits = list(_edits(tree or trigger_sites(text), unstable, definitions))
        for at, name, replacement in reversed(edits):
            text = text[:at] + replacement + text[at + len(name):]
        return text

    for path in files or ():
        files[path] = rewrite(files[path], parsed[path])
    for elem in root.findall("Element/ScriptCode"):
        if elem.text:
            elem.text = rewrite(elem.text)
    for path, line in sites:
        report.append(f"Blocked\t0\tDynamic callback while active at {path}:{line}")
    definition = (
        galaxy("DynamicTriggers")
        .replace("@slots", str(CAPACITY + 1))
        .replace("@capacity", str(CAPACITY))
    )
    tree = root.find("Root")
    tree.insert(0, ET.Element("Item", Type="CustomScript", Id=WATCH_ID))
    script = ET.SubElement(root, "Element", Type="CustomScript", Id=WATCH_ID)
    ET.SubElement(script, "ScriptCode").text = block(definition)
    code = code[:start] + rewrite(tail, parsed["MapScript.galaxy"])
    native = re.search(
        r'(?im)^[ \t]*include\s+"TriggerLibs[\\/]NativeLib(?:\.galaxy)?"[^\n]*\n', code
    )
    at = native.end() if native else 0
    return code[:at] + definition + "\n" + code[at:], True
