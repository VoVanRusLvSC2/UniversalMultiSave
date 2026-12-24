"""Public UI actions must appear in the editor even when the adapter is split."""
from pathlib import Path
import xml.etree.ElementTree as ET

from ums_scenario.verification.editor_tree import visible_functions


mod = Path("UniversalMultiSave.SC2Mod")
library = ET.parse(mod / "Triggers").getroot().find("Library")
strings = (mod / "enUS.SC2Data/LocalizedData/TriggerStrings.txt").read_text("utf-8-sig")
labels = dict(line.split("=", 1) for line in strings.splitlines() if "=" in line)
paths = visible_functions(library)
locales = sorted(mod.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"))
assert len(locales) >= 12
required = set()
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
    required.update(("FunctionDef/Name/lib_A55E0401_" + ident,
                     "FunctionDef/Grammar/lib_A55E0401_" + ident,
                     "Category/Name/lib_A55E0401_" + parent))
    assert node.find("FlagAction") is not None
    params = [library.find("Element[@Type='ParamDef'][@Id='" + p.get("Id") + "']")
              for p in node.findall("Parameter")]
    assert [p.findtext("Identifier") for p in params] == arguments.split()
    target = "trigger" if name.endswith("Builder") else "int"
    assert [p.find("ParameterType/Type").get("Value") for p in params] == ["string", target]
    ET.SubElement(node, "FlagHidden")
    assert ident not in visible_functions(library)
    node.remove(node.find("FlagHidden"))
for path in locales:
    localized = dict(line.split("=", 1) for line in path.read_text("utf-8-sig").splitlines() if "=" in line)
    for key in required:
        assert localized.get(key, "").strip(), (path, key)
print(f"PASS Custom Interface tree, signatures, hidden actions and labels in {len(locales)} locales")
