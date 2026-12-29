"""Construct an editable entry point before the map-specific compiler runs."""

from .native import map_core
import xml.etree.ElementTree as ET

from . import source as bind
from .analysis.call_graph import current_effects
from .frontend.recovery_ast import _analysis

LIB = "A55E0401"
E = ET.SubElement


def default_id(path):
    """Keep the same bank ID when the map is moved between computers."""
    return map_core().default_id(path.stem)


def expose_script(folder):
    """Preserve a script-only map in an include called from the editor's InitCustomScript."""
    map_core().expose_checked(_analysis(), current_effects(), folder)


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
    xml = map_core().install_startup(_analysis(), current_effects(), folder, map_id, title, in_memory)
    if xml is not None:
        parser = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True, insert_pis=True))
        return ET.fromstring(xml, parser=parser)


def game_revision(folder):
    """Fingerprint original gameplay files, never the generated UMS or session ID."""
    return map_core().game_revision(folder)
