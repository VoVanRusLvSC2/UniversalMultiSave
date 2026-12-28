"""Publish an SC2 MPQ through the native map.export archive adapter."""
from pathlib import Path
from .native import map_core

ADAPTER = Path(__file__).resolve().parents[1] / "packer" / "sc2-mcp-archive.exe"


def pack_map(root, work, stage_map, progress):
    """Keep the archive private until all component bytes round-trip."""
    return pack_components(root, work, stage_map, progress,
                           ("mapinfo", "mapscript.galaxy", "componentlist.sc2components"))


def pack_components(root, work, stage_map, progress, required):
    """Use the same MPQ byte verification for release mods and maps."""
    progress("Packing SC2Map" if "mapinfo" in required else "Packing SC2Mod")
    packed = map_core().pack_components(root, work, ADAPTER, required)
    progress("Verifying packed map")
    check = work / "Check.SC2Map"
    stage_map(Path(packed.path), check)
    packed.verify(check)
    return Path(packed.path)
