"""Watch opaque trigger registrations without re-evaluating the callback expression."""

import re
import xml.etree.ElementTree as ET

from ..parser.lexer import tokens
from ..source import block
from ..templates import galaxy
from .frames import CAPACITY

WATCH_ID = "AB17D001"


def registrations(source, unstable):
    """Include computed names and callbacks without a stable global handle."""
    if "TriggerCreate" not in source:
        return
    stream = list(tokens(source))
    for i, t in enumerate(stream[:-3]):
        if t.text != "TriggerCreate" or stream[i + 1].text != "(":
            continue
        target = stream[i + 2]
        if (
            target.kind != "string"
            or stream[i + 3].text != ")"
            or target.text[1:-1] in unstable
        ):
            yield t


def instrument_dynamic(root, code, files, unstable, report):
    """Keep local, XML and exported map calls in sync. Skip embedded libraries."""
    start = code.find(
        "// Global Structures", max(0, code.find("void libA55E0401_InitLib ("))
    )
    start = max(start, 0)
    tail = code[start:]
    sources = {"MapScript.galaxy": tail, **(files or {})}
    sites = [
        (path, t.line)
        for path, text in sources.items()
        for t in registrations(text, unstable)
    ]
    if not sites:
        return code, False
    if root.find(f"Element[@Id='{WATCH_ID}']") is not None:
        raise ValueError("Dynamic trigger guard ID collision")

    def rewrite(text):
        edits = [(t, "UMSW_WatchCreate") for t in registrations(text, unstable)]
        if "TriggerDestroy" in text:
            stream = list(tokens(text))
            edits.extend(
                (t, "UMSW_WatchDestroy")
                for i, t in enumerate(stream[:-1])
                if t.text == "TriggerDestroy" and stream[i + 1].text == "("
            )
        for t, name in sorted(edits, key=lambda e: e[0].start, reverse=True):
            text = text[: t.start] + name + text[t.end :]
        return text

    for path in files or ():
        files[path] = rewrite(files[path])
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
    code = code[:start] + rewrite(tail)
    native = re.search(
        r'(?im)^[ \t]*include\s+"TriggerLibs[\\/]NativeLib(?:\.galaxy)?"[^\n]*\n', code
    )
    at = native.end() if native else 0
    return code[:at] + definition + "\n" + code[at:], True
