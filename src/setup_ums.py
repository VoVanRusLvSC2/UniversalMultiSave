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
from pathlib import Path

import scenario_bind as bind
from ums_scenario.installation import add_start, default_id

from map_io.archive import read_entry, stage_map
from map_io.embed import embed, link_local_mods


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
        if source.is_file():
            result = pack_map(result, Path(work), stage_map, lambda _: None)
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
        startup_tree = add_start(original,map_id,title,in_memory=True)
        result=Path(work)/"Result.SC2Map"
        progress("Compiling scenario and recording coverage")
        bind.expand(original,result,expanded=expanded,keep=expanded,banks_only=not expanded,players=players,dependencies=dependencies,revision=revision,
                    _startup_tree=startup_tree)
        del startup_tree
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
    from wizard.ums_wizard import launch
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
