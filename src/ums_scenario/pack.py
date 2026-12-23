"""Publish an SC2 MPQ through the native map.export archive adapter."""
from pathlib import Path
import subprocess
from .undo import component_hashes, digest, index

ADAPTER = Path(__file__).resolve().parents[1] / "packer" / "sc2-mcp-archive.exe"
EXPECTED = "d2954c6b906551d4f8c947a55c49ebaf3e70f07b4c81fdbdaf729b59b246a576"


def pack_map(root, work, stage_map, progress):
    """Keep the archive private until all component bytes round-trip."""
    return pack_components(root, work, stage_map, progress,
                           ("mapinfo", "mapscript.galaxy", "componentlist.sc2components"))


def pack_components(root, work, stage_map, progress, required):
    """Use the same MPQ byte verification for release mods and maps."""
    progress("Packing SC2Map" if "mapinfo" in required else "Packing SC2Mod")
    if not ADAPTER.is_file() or digest(ADAPTER) != EXPECTED:
        raise RuntimeError("Missing or damaged map packer. Reinstall UMS Setup.")
    files = index(root)
    for name in required:
        if name not in files:
            raise ValueError(f"Missing game component {name}")
    if len(files) > 50000:
        raise ValueError("Too many components to verify this map.")
    plan = work / "plan.tsv"
    with plan.open("x", encoding="utf-8", newline="\n") as out:
        for key in sorted(files):
            name = files[key].relative_to(root).as_posix()
            if any(ord(c) < 32 for c in name):
                raise ValueError("Invalid map component name")
            out.write(f"{name}\t{name}\t0\t0\t0\n")
    packed = work / "Packed.SC2Map"
    run = subprocess.run([ADAPTER, "pack", root, packed, plan], cwd=work,
                         creationflags=subprocess.CREATE_NO_WINDOW,
                         capture_output=True, encoding="utf-8", errors="replace")
    if run.returncode or not packed.is_file():
        raise RuntimeError("Map packing failed. " + (run.stderr or run.stdout)[-400:])
    progress("Verifying packed map")
    check = work / "Check.SC2Map"
    stage_map(packed, check)
    actual = index(check)
    if actual.keys() != files.keys():
        raise ValueError("Packed map component list changed.")
    for key, expected, unpacked in component_hashes(files, actual):
        if expected != unpacked:
            raise ValueError(f"Packed component failed verification: {key}")
    return packed
