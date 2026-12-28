"""Flush the current GUI tree once into the shared native publication transaction."""
from pathlib import Path
import xml.etree.ElementTree as ET

from ums_scenario.native import map_core
from .metadata import PLAYER_SLOTS


def write_copy(
    source,
    target,
    root,
    code,
    map_id,
    review,
    has_adapter,
    local_files=None,
    slots=PLAYER_SLOTS,
):
    """Publish the components folder only after all XML and scripts were written."""
    ET.indent(root, space="    ")
    triggers = ET.tostring(root, encoding="utf-8", xml_declaration=True).decode("utf-8")
    helper = root.find("Element[@Type='FunctionDef'][@Id='AB220000']") is not None
    scripts = {Path(path).as_posix(): text for path, text in (local_files or {}).items()}
    map_core().write_scenario(
        source, target, map_id, list(slots), triggers, code, review, scripts, helper, has_adapter,
    )
    print(target, target.with_suffix(".tsv"), sep="\n")
