"""Public UI actions must appear in the editor even when the adapter is split."""
from pathlib import Path
import xml.etree.ElementTree as ET

from ums_scenario.verification.editor_tree import visible_functions


mod = Path("UniversalMultiSave.SC2Mod")
library = ET.parse(mod / "Triggers").getroot().find("Library")
strings = (mod / "enUS.SC2Data/LocalizedData/TriggerStrings.txt").read_text("utf-8-sig")
labels = dict(line.split("=", 1) for line in strings.splitlines() if "=" in line)
paths = visible_functions(library)
for name, arguments in [
    ("UMS_RegisterControl", "key controlId"),
    ("UMS_RegisterDialog", "key dialogId"),
    ("UMS_RegisterDialogBuilder", "key builder"),
]:
    node = next(e for e in library.findall("Element[@Type='FunctionDef']")
                if labels.get("FunctionDef/Name/lib_A55E0401_" + e.get("Id")) == name)
    ident = node.get("Id")
    parent, = paths[ident]
    assert labels["Category/Name/lib_A55E0401_" + parent] == "20. Custom Interface"
    assert node.find("FlagAction") is not None
    params = [library.find("Element[@Type='ParamDef'][@Id='" + p.get("Id") + "']")
              for p in node.findall("Parameter")]
    assert [p.findtext("Identifier") for p in params] == arguments.split()
    target = "trigger" if name.endswith("Builder") else "int"
    assert [p.find("ParameterType/Type").get("Value") for p in params] == ["string", target]
    ET.SubElement(node, "FlagHidden")
    assert ident not in visible_functions(library)
    node.remove(node.find("FlagHidden"))
print("PASS Custom Interface editor paths, parameter order and hidden action detection")
