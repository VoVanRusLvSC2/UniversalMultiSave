"""Construct an editable entry point before the map-specific compiler runs."""

from .native import map_core
import re
import xml.etree.ElementTree as ET

from . import source as bind
from .analysis.call_graph import functions, suspending

LIB = "A55E0401"
E = ET.SubElement


def default_id(path):
    """Keep the same bank ID when the map is moved between computers."""
    return map_core().default_id(path.stem)


def expose_script(folder):
    """Preserve a script-only map in an include called from the editor's InitCustomScript."""
    # Expanded mode also checks the Recovery call graph and supplied dependency
    # effects. The native rewrite performs its own lexical validation.
    text = bind.read(folder / "MapScript.galaxy")
    if "InitMap" in suspending(list(functions(text))):
        raise ValueError(
            "The script initializer can suspend. Move delayed actions to a map event."
        )
    map_core().expose_script(folder)


def link_mod(folder):
    """Attach the installed mod only for standalone Expanded CLI output."""
    xml = folder / "DocumentInfo"
    tree = ET.parse(xml)
    deps = tree.find("Dependencies")
    if deps is None:
        deps = E(tree.getroot(), "Dependencies")
    E(deps, "Value").text = "file:Mods/UniversalMultiSave.SC2Mod"
    tree.write(xml, encoding="utf-8", xml_declaration=True)
    script = folder / "MapScript.galaxy"
    script.write_text(
        bind.read(script).replace(
            'include "UMSMapSource"', 'include "LibA55E0401"\ninclude "UMSMapSource"', 1
        ),
        "utf8",
    )


def add_start(folder, map_id, title, *, in_memory=False):
    """Add one GUI map-init action plus matching Galaxy for the adapter to analyze."""
    xml, script = folder / "Triggers", folder / "MapScript.galaxy"
    if not all(
        (folder / f).is_file()
        for f in (
            "MapScript.galaxy",
            "MapInfo",
            "DocumentInfo",
            "ComponentList.SC2Components",
        )
    ):
        raise ValueError("Save the map with editable triggers in the SC2 Editor first.")
    def load_tree():
        parser = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))
        return ET.parse(xml, parser=parser).getroot()

    root = load_tree() if xml.exists() else None
    # Match the comment-free parser's empty document test. Text following
    # a comment is stored on the comment node itself by this parser.
    if root is None or (
        root.tag == "TriggerData" and not root.attrib and not (root.text or "").strip()
        and all(child.tag is ET.Comment and not (child.tail or "").strip() for child in root)
    ):
        expose_script(folder)
        root = load_tree()
    code = bind.read(script)
    if (
        LIB in code
        or LIB in bind.read(xml)
        or "universalmultisave.sc2mod" in bind.read(folder / "DocumentInfo").lower()
        or "gt_UMSStart" in code
    ):
        raise ValueError("UMS is already present. Choose the original map without UMS.")
    if not re.search(r"(?m)^\s*void\s+InitMap\s*\(\s*\)\s*\{", bind.clean(code)):
        raise ValueError("The map has no editor InitMap function.")
    ids = [f"AB2600{i:02X}" for i in range(6)]
    if {n.get("Id") for n in root.findall("Element")} & set(ids):
        raise ValueError("A trigger ID conflicts with the installer.")
    tree = root.find("Root")
    if tree is None:
        raise ValueError("Missing GUI root. Export the editable map.")
    E(tree, "Item", Type="Trigger", Id=ids[0])
    # Only inject when the grammar and the source lexer agree on the entry.
    from .frontend.recovery_ast import entry_span
    span = entry_span(code)
    bounds = (span[0], span[2]) if span is not None else None
    code, actions = map_core().startup_actions(code, map_id, title, bounds)
    root.extend(ET.fromstring(f"<Elements>{actions}</Elements>"))
    if not in_memory:
        ET.ElementTree(root).write(xml, encoding="utf-8", xml_declaration=True)
    script.write_text(code, "utf-8")
    if in_memory:
        return root


def game_revision(folder):
    """Fingerprint original gameplay files, never the generated UMS or session ID."""
    return map_core().game_revision(folder)
