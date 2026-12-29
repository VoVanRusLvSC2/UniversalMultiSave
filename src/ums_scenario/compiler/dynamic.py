"""Apply a single observer plan to exported Galaxy, local includes and GUI snippets."""
import xml.etree.ElementTree as ET

from ..frontend.recovery_ast import trigger_sites
from ..native import core
from ..source import block

WATCH_ID = "AB17D001"


def instrument_dynamic(root, code, files, unstable, report):
    """Plan all source and XML changes before publishing any replacements."""
    start = core.DynamicObserver.scope(code)
    # Keep the exported map separate from any similarly named editor file.
    sources = [(None, code[start:]), *(files or {}).items()]
    parsed = [trigger_sites(text) for _, text in sources]
    definitions = {name for _, funcs in parsed for name in funcs}
    observer = core.DynamicObserver(unstable, definitions)
    changes, sites = {}, []
    for (path, text), (calls, local) in zip(sources, parsed, strict=True):
        if not calls:
            continue
        changes[path], lines = observer.rewrite(text, calls, set(local))
        offset = code.count("\n", 0, start) if path is None else 0
        label = "MapScript.galaxy" if path is None else path
        sites.extend((label, line + offset) for line in lines)
    if not sites:
        return code, False
    if root.find(f"Element[@Id='{WATCH_ID}']") is not None:
        raise ValueError("Dynamic trigger guard ID collision")

    updated, definition = observer.install(code[:start] + changes.pop(None, sources[0][1]))
    snippets = []
    for elem in root.findall("Element/ScriptCode"):
        if elem.text:
            calls, local = trigger_sites(elem.text)
            if calls:
                replacement, _ = observer.rewrite(elem.text, calls, set(local))
                snippets.append((elem, replacement))
    tree = root.find("Root")
    if tree is None:
        raise ValueError("Missing editor root for dynamic trigger guards")
    tree.insert(0, ET.Element("Item", Type="CustomScript", Id=WATCH_ID))
    script = ET.SubElement(root, "Element", Type="CustomScript", Id=WATCH_ID)
    ET.SubElement(script, "ScriptCode").text = block(definition)
    if files is not None:
        files.update(changes)
    for elem, text in snippets:
        elem.text = text
    for path, line in sites:
        report.append(f"Blocked\t0\tDynamic callback while active at {path}:{line}")
    return updated, True
