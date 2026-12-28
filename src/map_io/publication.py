"""Write exactly the local scripts inspected during the final audit."""
from pathlib import Path
import shutil
import tempfile
import xml.etree.ElementTree as ET

from ums_scenario.source import read
from .metadata import PLAYER_SLOTS
from .preloads import register_banks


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
    report = target.with_suffix(".tsv")
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        out = Path(temp) / target.name
        shutil.copytree(source, out)
        for relative, changed in (local_files or {}).items():
            if changed != read(out / relative):
                (out / relative).write_text(changed, "utf8")
        # Standalone installation. Preserve every bank owned by the map itself.
        banks = out / "BankList.xml"
        bank_root = (
            ET.parse(banks).getroot() if banks.exists() else ET.Element("BankList")
        )
        register_banks(bank_root, map_id, slots)
        ET.indent(bank_root, space="    ")
        ET.ElementTree(bank_root).write(banks, encoding="utf-8", xml_declaration=True)
        ET.indent(root, space="    ")
        ET.ElementTree(root).write(
            out / "Triggers", encoding="utf-8", xml_declaration=True
        )
        (out / "MapScript.galaxy").write_text(code, "utf8")
        for loc in out.glob("*.SC2Data/LocalizedData/TriggerStrings.txt"):
            with loc.open("a", encoding="utf8") as f:
                if (
                    root.find("Element[@Type='FunctionDef'][@Id='AB220000']")
                    is not None
                ):
                    f.write(
                        "\nFunctionDef/Name/AB220000=UMS - Preload map banks\nFunctionDef/Grammar/AB220000=Preload banks for "
                        + map_id
                        + "\n"
                    )
                if has_adapter:
                    f.write("CustomScript/Name/AB170000=UMS - Automatic bindings\n")
        out.rename(target)
    report.write_text(review, "utf-8-sig")
    print(target, report, sep="\n")
