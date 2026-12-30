"""Apply a single observer plan to exported Galaxy, local includes and GUI snippets."""
import xml.etree.ElementTree as ET

from ..frontend.recovery_ast import _analysis
from ..native import core
from ..source import block

WATCH_ID = "AB17D001"


def instrument_dynamic(root, code, files, unstable, report):
    """Plan all source and XML changes before publishing any replacements."""
    paths = list(files or {})
    nodes = [elem for elem in root.findall("Element/ScriptCode") if elem.text]
    plan = core.dynamic_plan(
        _analysis(), code, [(str(path), files[path]) for path in paths],
        [elem.text for elem in nodes], set(unstable),
    )
    if plan is None:
        return code, False
    updated, definition, changes, snippets, notes = plan
    if root.find(f"Element[@Id='{WATCH_ID}']") is not None:
        raise ValueError("Dynamic trigger guard ID collision")
    tree = root.find("Root")
    if tree is None:
        raise ValueError("Missing editor root for dynamic trigger guards")
    tree.insert(0, ET.Element("Item", Type="CustomScript", Id=WATCH_ID))
    script = ET.SubElement(root, "Element", Type="CustomScript", Id=WATCH_ID)
    ET.SubElement(script, "ScriptCode").text = block(definition)
    for i, text in changes:
        files[paths[i]] = text
    for i, text in snippets:
        nodes[i].text = text
    report.extend(notes)
    return updated, True
