"""Install UMS into a fresh editable copy. No changes to the SC2 installation."""
import argparse
import json
import os
import re
import shutil
import sys
import tempfile
import zipfile
from ums_scenario.pack import pack_map
from ums_scenario.outputs import publish, recovery
from ums_scenario.undo import restore_components, undo_path, write_undo
import xml.etree.ElementTree as ET
from pathlib import Path, PureWindowsPath

import scenario_bind as bind
from ums_scenario.installation import LIB, add_start, default_id

MOD = Path(__file__).resolve().with_name("UniversalMultiSave.SC2Mod")


def read_entry(archive, raw, block):
    """MPQs can mix compressed and full-size raw sectors in the same asset."""
    import bz2
    import struct
    import zlib
    import mpyq

    error = "Cannot read this archive entry. Export SC2Components in the editor."
    if block.flags & mpyq.MPQ_FILE_ENCRYPTED:
        raise ValueError(error)
    if not block.size:
        return b""
    if block.flags & mpyq.MPQ_FILE_SINGLE_UNIT:
        try:
            return archive.read_file(raw) or b""
        except (RuntimeError, OSError, zlib.error, TypeError) as exc:
            raise ValueError(error) from exc
    archive.file.seek(archive.header["offset"] + block.offset)
    data = archive.file.read(block.archived_size)
    if len(data) != block.archived_size:
        raise ValueError(error)
    if not block.flags & mpyq.MPQ_FILE_COMPRESS:
        return data
    sector = 512 << archive.header["sector_size_shift"]
    n = (block.size + sector - 1) // sector
    table = 4 * (n + 1 + bool(block.flags & mpyq.MPQ_FILE_SECTOR_CRC))
    if table > len(data):
        raise ValueError(error)
    offsets = struct.unpack_from(f"<{n+1}I", data)
    if offsets[0] < table or offsets[-1] > len(data):
        raise ValueError(error)
    parts = []
    for i, (start, end) in enumerate(zip(offsets, offsets[1:])):
        expected = min(sector, block.size - i * sector)
        if not 0 < end - start <= expected:
            raise ValueError(error)
        chunk = data[start:end]
        if len(chunk) < expected:
            try:
                if chunk[0] == 2:
                    chunk = zlib.decompress(chunk[1:])
                elif chunk[0] == 16:
                    chunk = bz2.decompress(chunk[1:])
                else:
                    raise ValueError(error)
            except (OSError, EOFError, zlib.error) as exc:
                raise ValueError(error) from exc
        if len(chunk) != expected:
            raise ValueError(error)
        parts.append(chunk)
    return b"".join(parts)


def stage_map(source, folder):
    """Read an editable archive or components directory into a private work folder."""
    if source.is_dir():
        if any(p.is_symlink() or getattr(p,"is_junction",lambda: False)() for p in source.rglob("*")):
            raise ValueError("Choose a map without symbolic links or junctions.")
        shutil.copytree(source, folder)
        return
    if source.suffix.lower() != ".sc2map":
        raise ValueError("Choose an editable .SC2Map or ComponentList.SC2Components.")
    try:
        import mpyq
    except ImportError as exc:
        raise ValueError("Use the bundled app or export SC2Components in the editor.") from exc
    with source.open("rb") as stream:
        archive = mpyq.MPQArchive(stream)
        if not archive.files or len(archive.files) > 50000:
            raise ValueError("Export SC2Components in the editor to keep every file.")
        known = set()
        for raw in archive.files:
            name = raw.decode("utf-8")
            path = PureWindowsPath(name)
            if (not path.parts or path.anchor or ":" in name or ".." in path.parts or
                    any(p.endswith((" ", ".")) or PureWindowsPath(p).is_reserved() for p in path.parts)
                    or path in known):
                raise ValueError("Unsafe or duplicate archive path.")
            known.add(path)
            destination = folder.joinpath(*path.parts)
            if not destination.resolve().is_relative_to(folder.resolve()):
                raise ValueError("Archive entry outside the map.")
            entry = archive.get_hash_table_entry(raw)
            if entry is None:
                raise ValueError("Incomplete file list. Export SC2Components first.")
            block = archive.block_table[entry.block_table_index]
            data = read_entry(archive, raw, block)
            if len(data) != block.size:
                raise ValueError("Incomplete archive entry. Export SC2Components first.")
            destination.parent.mkdir(exist_ok=True, parents=True)
            destination.write_bytes(data)
        # Reject unlisted files instead of publishing a silently truncated map.
        listed = {archive.get_hash_table_entry(f).block_table_index for f in archive.files}
        for special in (b"(listfile)", b"(attributes)", b"(signature)"):
            entry = archive.get_hash_table_entry(special)
            if entry: listed.add(entry.block_table_index)
        if any(i not in listed and b.size for i,b in enumerate(archive.block_table)):
            raise ValueError("Some files are not listed. Export SC2Components first.")


def embed(folder):
    """Install the exact editor-generated library and its local art and data."""
    xml=folder/"Triggers"
    text=bind.read(xml)
    library=ET.parse(MOD/"Triggers").find(f"Library[@Id='{LIB}']")
    if library is None: raise ValueError("Incomplete UMS distribution.")
    start=text.index(">",text.index("<TriggerData"))+1
    text=text[:start]+"\n    "+ET.tostring(library,encoding="unicode")+text[start:]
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


def edit_manifest(source):
    """Only read scalar settings from a sibling file. Never follow paths from a map."""
    meta = source.with_suffix(".ums-edit.json")
    if not meta.is_file() or source.suffix.lower() != ".sc2map":
        return None
    data = json.loads(meta.read_text("utf-8"))
    if data.get("schema") != 1 or not isinstance(data.get("id"),str):
        raise ValueError("Invalid UMS authoring settings.")
    bind.bank_names(data["id"])
    return data


def author_folder(target):
    return target.with_name(target.stem + "_Edit.SC2Map")


def remove_ums(source, backup=None):
    """Export a new authoring copy. Keep both the game and its undo file intact."""
    source = Path(source).resolve(strict=True)
    if source.name.lower() == "componentlist.sc2components":
        source = source.parent
    if source.is_dir() and not (source / "ComponentList.SC2Components").is_file():
        raise ValueError("Choose a map or ComponentList.SC2Components.")
    backup = Path(backup) if backup else recovery(source)
    if not backup.is_file():
        raise ValueError("Select the matching .ums-undo.zip or open the Edit project.")
    with tempfile.TemporaryDirectory(dir=source.parent, prefix="ums-") as work:
        result = Path(work) / "Clean.SC2Map"
        stage_map(source, result)
        try:
            restore_components(result, backup)
        except (KeyError, zipfile.BadZipFile, RuntimeError) as error:
            raise ValueError("This undo archive is damaged.") from error
        stem = source.stem + "_Clean"
        target = source.with_name(stem + ".SC2Map")
        i = 1
        while target.exists():
            i += 1
            target = source.with_name(f"{stem}_{i}.SC2Map")
        result.rename(target)
    return target


def prepared_folder(source):
    if not source.is_dir():
        return False
    script = source / "MapScript.galaxy"
    if not script.is_file() or script.is_symlink():
        return False
    with script.open("rb") as stream:
        return b"libA55E0401_" in stream.read(65536) and (source / "BankList.xml").is_file()


def prepare(source, map_id="", players=None, expanded=True, dependencies=(), local_mods=(), progress=lambda message: None, *, packed=True):
    """Compile fresh maps or pack a previous UMS gameplay folder once."""
    source=Path(source).resolve(strict=True)
    if source.name.lower()=="componentlist.sc2components": source=source.parent
    if source.is_dir() and (source.parent==source or not (source/"ComponentList.SC2Components").is_file()):
        raise ValueError("Choose ComponentList.SC2Components inside your editable map.")
    repack = packed and prepared_folder(source)
    if repack and (map_id or players or local_mods or dependencies or not expanded):
        raise ValueError("To change settings, rebuild from the original or the Edit project.")
    edit = edit_manifest(source)
    map_id = map_id or (edit["id"] if edit else default_id(source))
    if edit and players is None and edit.get("players"):
        players = [int(p) for p in edit["players"]]
    bind.bank_names(map_id)
    title=re.sub(r"[^a-zA-Zа-яА-ЯёЁ0-9 ._()-]"," ",source.stem).strip()[:40] or map_id
    stem = source.stem.removesuffix("_Edit") if edit else source.stem + "_UMS"
    if edit:
        title = edit.get("title",title)
        if not isinstance(title,str) or not re.fullmatch(r"[a-zA-Zа-яА-ЯёЁ0-9 ._()-]{1,40}",title):
            raise ValueError("Invalid UMS map title.")
    if repack: stem=source.stem+"_Play"
    target=source.with_name(stem+".SC2Map")
    i=1
    while not packed and (target.exists() or target.with_suffix(".tsv").exists() or undo_path(target).exists()
           or author_folder(target).exists() or author_folder(target).with_suffix(".ums-edit.json").exists()):
        i+=1
        target=source.with_name(f"{stem}_{i}.SC2Map")
    with tempfile.TemporaryDirectory(dir=source.parent,prefix="ums-") as work:
        original=Path(work)/"Source.SC2Map"
        progress("Reading map")
        stage_map(source,original)
        if repack:
            archive = pack_map(original, Path(work), stage_map, progress)
            progress("Publishing files")
            return publish(archive, target, undo_path(source), source.with_suffix(".tsv"))
        # No GUI conversion, ID rewrites, UMS library or runtime event registrations
        # are ever written to the authoring tree. Only compile a temporary clone.
        author = source if edit else author_folder(target)
        staged_edit = Path(work)/"Edit.SC2Map"
        # Freeze the build input before inserting load_UMS. Edit may change later.
        shutil.copytree(original, staged_edit)
        link_local_mods(staged_edit, local_mods)
        progress("Connecting the library")
        from ums_scenario.installation import game_revision
        revision=game_revision(original)
        add_start(original,map_id,title)
        result=Path(work)/"Result.SC2Map"
        progress("Compiling scenario and recording coverage")
        bind.expand(original,result,expanded=expanded,keep=expanded,banks_only=not expanded,players=players,dependencies=dependencies,revision=revision)
        progress("Embedding runtime")
        embed(result)
        linked = link_local_mods(result, local_mods)
        if linked:
            with result.with_suffix(".tsv").open("a", encoding="utf-8") as audit:
                for ref in linked:
                    audit.write(f"LocalMod\t1\t{ref}\tRequired in the game Mods folder\n")
        from ums_scenario.analysis.evidence import record
        with result.with_suffix(".tsv").open("a", encoding="utf-8") as audit:
            audit.write(record(staged_edit, "Edit"))
            audit.write(record(result, "Game"))
        undo = Path(work) / "undo.zip"
        progress("Creating recovery archive")
        write_undo(staged_edit, result, undo)
        game = pack_map(result, Path(work), stage_map, progress) if packed else result
        progress("Publishing files")
        if packed:
            return publish(game, target, undo, result.with_suffix(".tsv"))
        report=target.with_suffix(".tsv")
        if target.exists() or report.exists(): raise FileExistsError(target)
        if expanded:
            if not edit:
                settings = author.with_suffix(".ums-edit.json")
                payload = {"schema":1,"id":map_id,"title":title,"players":players}
                with settings.open("x", encoding="utf-8") as handle:
                    json.dump(payload,handle,ensure_ascii=False,indent=2)
                try:
                    staged_edit.rename(author)
                except Exception:
                    settings.unlink()
                    raise
            with result.with_suffix(".tsv").open("a",encoding="utf-8") as audit:
                audit.write(f"Authoring\t{author.name}\tEdit this source and rebuild with UMS Setup.\n")
        undo.rename(undo_path(target))
        try:
            result.with_suffix(".tsv").rename(report)
            try:
                game.rename(target)
            except Exception:
                report.unlink()
                raise
        except Exception:
            undo_path(target).unlink()
            raise
    return target


def window(smoke=False, initial=None):
    from ums_wizard import launch
    launch(prepare, remove_ums, stage_map, edit_manifest, author_folder, smoke, initial)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    operation=parser.add_mutually_exclusive_group()
    operation.add_argument("map",nargs="?",type=Path,help="Drop a map on the EXE to build it automatically")
    operation.add_argument("--prepare",type=Path)
    operation.add_argument("--remove",type=Path,help="Create a clean copy without UMS using the matching .ums-undo.zip")
    parser.add_argument("--backup",type=Path,help="Recovery archive for a renamed or packed game map")
    parser.add_argument("--smoke",action="store_true")
    parser.add_argument("--components", action="store_true", help="Keep the game copy as a component folder instead of an MPQ")
    parser.add_argument("--basic",action="store_true")
    parser.add_argument("--id",default="")
    parser.add_argument("--dependency",type=Path,action="append",default=[])
    parser.add_argument("--local-mod",type=Path,action="append",default=[],
                        help="Link an installed SC2Mod under StarCraft II/Mods in the copy. Repeat for multiple mods.")
    args=parser.parse_args()
    if args.backup and not args.remove:
        parser.error("--backup requires --remove")
    if args.prepare or args.remove:
        try:
            if args.remove:
                print(remove_ums(args.remove,args.backup))
            else:
                print(prepare(args.prepare,args.id,expanded=not args.basic,dependencies=args.dependency,local_mods=args.local_mod,packed=not args.components))
        except (ValueError,OSError,ET.ParseError,RuntimeError) as error:
            # A windowed PyInstaller build must not wait for a modal error
            # dialog when invoked non-interactively by a build script.
            if sys.stderr is not None:
                print(error,file=sys.stderr)
            raise SystemExit(2) from None
    else: window(args.smoke,args.map)
