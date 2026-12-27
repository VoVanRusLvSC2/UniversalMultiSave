from pathlib import Path
from hashlib import sha256
import os
import re
import sys
import shutil
import xml.etree.ElementTree as ET

import scenario_bind as bind
from ums_scenario.installation import LIB

MOD = Path(__file__).resolve().parents[1] / "UniversalMultiSave.SC2Mod"


def _library(path):
    # Only the distributed library is shared. Each map's own XML, including
    # editable user triggers, is always read fresh and spliced independently.
    data = path.read_bytes()

    def serialize():
        library = ET.fromstring(data).find(f"Library[@Id='{LIB}']")
        if library is None:
            raise ValueError("Incomplete UMS distribution.")
        return ET.tostring(library, encoding="unicode")

    cache = os.getenv("UMS_AST_CACHE")
    if not cache or cache == "off":
        return serialize()
    from ums_scenario.frontend.tree_cache import cached_result
    key = sha256(f"{sys.version}:{LIB}:".encode() + data).hexdigest()
    return cached_result(Path(cache) / "embedded-library-v1", key, serialize)


def embed(folder):
    """Install the exact editor-generated library and its local art and data."""
    xml=folder/"Triggers"
    text=bind.read(xml)
    library=_library(MOD/"Triggers")
    start=text.index(">",text.index("<TriggerData"))+1
    text=text[:start]+"\n    "+library+text[start:]
    xml.write_text(text,"utf-8")
    script=folder/"MapScript.galaxy"
    code=bind.read(script)
    body=bind.read(MOD/"Base.SC2Data/LibA55E0401.galaxy")
    # NativeLib declares libNtve_InitVariables, needed by the embedded mod itself.
    code=re.sub(r'(?mi)^[ \t]*include[ \t]+"TriggerLibs/NativeLib"[ \t]*$', '', code, count=1)
    # Map analysis has finished. The adapter must never instrument UMS itself.
    script.write_text(body+"\n"+code,"utf-8")
    # Supply the map's own strings as fallback when adding a client locale.
    components=folder/"ComponentList.SC2Components"
    tree=ET.parse(components)
    root=tree.getroot()
    declared={n.get("Locale") for n in root.findall("DataComponent[@Type='text']")}
    existing={d.name for d in folder.glob("????.SC2Data") if d.name.lower()!="base.sc2data"}
    fallback=folder/"enUS.SC2Data"/"LocalizedData"
    if not fallback.is_dir() and existing:
        fallback=folder/sorted(existing)[0]/"LocalizedData"
    languages=existing | {d.name for d in MOD.glob("????.SC2Data") if d.name.lower()!="base.sc2data"}
    # Clone before writing any UMS keys to the fallback. Preserve author strings once.
    if fallback.is_dir():
        for lang in languages-existing:
            shutil.copytree(fallback,folder/lang/"LocalizedData")
    for lang in sorted(languages):
        dest=folder/lang/"LocalizedData"
        src=MOD/lang/"LocalizedData"
        if not src.is_dir():
            src=MOD/"enUS.SC2Data/LocalizedData"
        dest.mkdir(exist_ok=True,parents=True)
        if lang[:4] not in declared:
            ET.SubElement(root,"DataComponent",Type="text",Locale=lang[:4]).text="GameText"
        version=dest.parent/"GameText.version"
        if not version.exists() and (src.parent/version.name).is_file():
            shutil.copyfile(src.parent/version.name,version)
        trigger=dest/"TriggerStrings.txt"
        before=bind.read(trigger) if trigger.exists() else ""
        trigger.write_text(before+"\nTrigger/Name/AB260000=UMS - Start\n"+bind.read(src/trigger.name),"utf-8-sig")
        game=dest/"GameStrings.txt"
        before=bind.read(game) if game.exists() else ""
        ui=[line for line in bind.read(src/game.name).splitlines() if line.startswith("UI/UMS42/")]
        game.write_text(before+"\n"+"\n".join(ui)+"\n","utf-8-sig")
    tree.write(components,encoding="utf-8",xml_declaration=True)
    rel=Path("Base.SC2Data/UI/Layout")
    (folder/rel).mkdir(parents=True,exist_ok=True)
    if (folder/rel/"UMS.SC2Layout").exists(): raise ValueError("Existing UMS layout.")
    shutil.copyfile(MOD/rel/"UMS.SC2Layout",folder/rel/"UMS.SC2Layout")
    for file,tag in [(rel/"DescIndex.SC2Layout","Desc"),(Path("Base.SC2Data/GameData/LightData.xml"),"Catalog")]:
        target=folder/file
        target.parent.mkdir(exist_ok=True,parents=True)
        text=bind.read(target) if target.exists() else f"<{tag}></{tag}>"
        if tag=="Desc": extra='<Include path="UI/Layout/UMS.SC2Layout"/>'
        else: extra=bind.read(MOD/file).split("<Catalog>",1)[1].split("</Catalog>",1)[0]
        if f"</{tag}>" not in text:
            if re.fullmatch(rf"\s*<{tag}\s*/>\s*",text): text=f"<{tag}></{tag}>"
            else: raise ValueError(f"Cannot merge {file.name}")
        target.write_text(text.replace(f"</{tag}>","\n"+extra+f"\n</{tag}>"),"utf-8")
        ET.parse(target)
    ET.parse(xml)


def link_local_mods(folder, mods):
    """Keep installed asset mods as relative dependencies, outside the UMS library."""
    if not mods:
        return []
    xml = folder / "DocumentInfo"
    tree = ET.parse(xml, parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True)))
    deps = tree.find("Dependencies")
    if deps is None:
        deps = ET.SubElement(tree.getroot(), "Dependencies")
    known = {
        spec.strip().replace("\\", "/").casefold()
        for value in deps.findall("Value")
        for spec in (value.text or "").split(",")
    }
    linked = []
    for path in mods:
        source = Path(path).resolve(strict=True)
        root = next((p for p in source.parents if p.name.casefold() == "mods"), None)
        if (root is None or source.suffix.casefold() != ".sc2mod"
                or source.name.casefold() == "universalmultisave.sc2mod"
                or any(c in source.relative_to(root).as_posix() for c in ",:\t\r\n")
                or (source.is_dir() and not (source / "DocumentInfo").is_file())
                or (source.is_file() and not source.stat().st_size)):
            raise ValueError("Choose a mod inside StarCraft II/Mods. UMS is already embedded.")
        ref = "file:Mods/" + source.relative_to(root).as_posix()
        if ref.casefold() not in known:
            ET.SubElement(deps, "Value").text = ref
            known.add(ref.casefold())
        if ref not in linked:
            linked.append(ref)
    ET.indent(tree, space="    ")
    tree.write(xml, encoding="utf-8", xml_declaration=True)
    return linked
