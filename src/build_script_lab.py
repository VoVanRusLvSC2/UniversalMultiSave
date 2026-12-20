"""Prepare an editable script checkpoint fixture through the public Expanded path."""

import shutil
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

import scenario_bind as bind
import setup_ums

SRC = Path(__file__).parent
NAME = "UMS_ScriptLab"
TITLE = "UMS Script Lab"


def author(folder):
    """Reuse the demo terrain and replace the demo's trigger tree in a private copy."""
    shutil.copytree(
        SRC / "UniversalMultiSave_Test.SC2Map",
        folder,
        ignore=shutil.ignore_patterns("BankList.xml"),
    )
    doc = folder / "DocumentInfo"
    tree = ET.parse(doc)
    deps = tree.find("Dependencies")
    for item in list(deps):
        if "UniversalMultiSave.SC2Mod" in (item.text or ""):
            deps.remove(item)
    tree.write(doc, encoding="utf-8", xml_declaration=True)
    for strings in folder.glob("*.SC2Data/LocalizedData/GameStrings.txt"):
        strings.write_text(
            f"DocInfo/Name={TITLE}\nDocInfo/DescShort=Crystal and reward rewind test\n",
            "utf8",
        )
    (folder / "Base.SC2Data").mkdir(exist_ok=True)
    shutil.copy2(SRC / "labs/Story.galaxy", folder / "Base.SC2Data/Story.galaxy")
    custom = bind.read(SRC / "labs/StoryInline.galaxy")
    root = ET.fromstring(
        '<TriggerData><Root><Item Type="CustomScript" Id="A0000011"/></Root></TriggerData>'
    )
    node = ET.SubElement(root, "Element", Type="CustomScript", Id="A0000011")
    ET.SubElement(node, "ScriptCode").text = bind.block(custom)
    triggers = folder / "Triggers"
    ET.ElementTree(root).write(triggers, encoding="utf-8", xml_declaration=True)
    script = folder / "MapScript.galaxy"
    script.write_text(
        'include "TriggerLibs/NativeLib"\n'
        + custom
        + "\nvoid InitMap () {\n    libNtve_InitLib();\n}\n",
        "utf8",
    )
    setup_ums.add_start(folder, NAME, TITLE)
    root = ET.parse(triggers).getroot()
    ET.SubElement(
        root.find("Element[@Type='Trigger']"),
        "Action",
        Type="FunctionCall",
        Id="A0000012",
    )
    action = ET.SubElement(root, "Element", Type="FunctionCall", Id="A0000012")
    ET.SubElement(
        action, "FunctionDef", Type="FunctionDef", Library="Ntve", Id="00000123"
    )
    ET.SubElement(action, "ScriptCode").text = bind.block("StorySetup();")
    ET.ElementTree(root).write(triggers, encoding="utf-8", xml_declaration=True)
    saved = bind.read(script)
    load = saved.index(";", saved.index("libA55E0401_gf_LoadUMS(")) + 1
    script.write_text(saved[:load] + "\n    StorySetup();" + saved[load:], "utf8")


def make(out):
    """Require actual script bindings and event guards before embedding the runtime."""
    dst = out / (NAME + ".SC2Map")
    with tempfile.TemporaryDirectory() as work:
        source = Path(work) / "Story.SC2Map"
        author(source)
        bind.expand(source, dst, expanded=True, keep=True, strict=True)
    report = bind.read(dst.with_suffix(".tsv"))
    if (
        "CustomWait\t2" not in report
        or report.count("ScriptPauseGuard\t") != 2
        or "Supported\tint\tstory[i0].chapters[i1].crystals\t" not in report
        or "Supported\tint\tpayouts\t" not in report
    ):
        raise ValueError("Script fixture lost coverage")
    setup_ums.embed(dst)


if __name__ == "__main__":
    import sys

    make(Path(sys.argv[1]))
