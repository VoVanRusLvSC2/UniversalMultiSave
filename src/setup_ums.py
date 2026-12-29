"""Install UMS into a fresh editable copy. No changes to the SC2 installation."""
import argparse
import json
import sys
from ums_scenario.native import map_core
from ums_scenario.analysis.dependencies import dependency_scope
from ums_scenario.pack import ADAPTER
from ums_scenario.outputs import storage
from ums_scenario.undo import undo_path
import xml.etree.ElementTree as ET
from pathlib import Path

import scenario_bind as bind
from ums_scenario.installation import add_start, default_id

from map_io.archive import stage_map
from map_io.embed import MOD, _library, embed


def edit_manifest(source):
    """Only read scalar settings from a sibling file. Never follow paths from a map."""
    data = map_core().edit_manifest(source)
    return json.loads(data) if data is not None else None


def author_folder(target):
    return Path(map_core().author_folder(target))


def remove_ums(source, backup=None):
    """Export a new authoring copy. Keep both the game and its undo file intact."""
    source = Path(source).resolve(strict=True)
    return Path(map_core().remove_ums(source, backup, storage(), ADAPTER))


def prepared_folder(source):
    return map_core().prepared_folder(source)


def prepare(source, map_id="", players=None, expanded=True, dependencies=(), local_mods=(),
            progress=lambda message: None, *, packed=True):
    """The Rust build owns the staging directory and publication transaction."""
    # Resolve supplied libraries before script-only staging can move InitMap.
    # The nested expansion reuses this snapshot, including transitive waits.
    def compile_scenario(*args):
        return compile_with_dependencies(*args, dependencies=dependencies)

    @dependency_scope
    def compile_with_dependencies(original, result, identity, title, slots, revision, *, dependencies):
        original = Path(original)
        startup = add_start(original, identity, title, in_memory=True)
        progress("Compiling scenario and recording coverage")
        bind.expand(
            original, Path(result), expanded=expanded, keep=expanded, banks_only=not expanded,
            players=slots, dependencies=dependencies, revision=revision, _startup_tree=startup,
        )

    target = map_core().prepare_map(
        Path(source).resolve(strict=True), (ADAPTER, storage(), MOD), map_id or "",
        list(players) if players is not None else None, not expanded, not packed,
        bool(dependencies), list(local_mods or ()), progress, compile_scenario, _library,
    )
    return Path(target)


def window(smoke=False, initial=None):
    from wizard.ums_wizard import launch
    launch(prepare, remove_ums, stage_map, edit_manifest, author_folder, smoke, initial)


if __name__=="__main__":
    # A GUI executable can inherit ANSI pipes even on Unicode Windows.
    # A path printed after a successful build must never turn it into a failure.
    for stream in (sys.stdout, sys.stderr):
        if stream is not None and not stream.isatty() and hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="backslashreplace")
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
