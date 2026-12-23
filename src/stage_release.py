"""Build the public SC2 archives into a new directory, without private fixtures."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

from map_io.archive import stage_map
from ums_scenario.pack import pack_map, pack_components

SRC = Path(__file__).resolve().parent


def stage(output):
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    if output.exists():
        raise FileExistsError(output)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        work = Path(tmp)
        payload = work / "public"
        payload.mkdir()
        lib = SRC / "UniversalMultiSave.SC2Lib"
        ET.parse(lib)
        shutil.copyfile(lib, payload / lib.name)
        labs = work / "labs"
        labs.mkdir()
        for script in ("build_labs.py", "build_script_lab.py"):
            subprocess.run([sys.executable, SRC / script, labs], cwd=SRC, check=True)
        sources = [SRC / "UniversalMultiSave.SC2Mod", SRC / "UniversalMultiSave_Test.SC2Map"]
        sources.extend(labs / f"UMS_{name}Lab.SC2Map" for name in
                       ("Scenario", "Combat", "Cinematic", "Stress", "Script"))
        for root in sources:
            folder = work / root.stem
            folder.mkdir()
            if root.suffix == ".SC2Mod":
                packed = pack_components(root, folder, stage_map, print,
                                         ("triggers", "componentlist.sc2components",
                                          "base.sc2data/liba55e0401.galaxy"))
            else:
                packed = pack_map(root, folder, stage_map, print)
            packed.rename(payload / root.name)
        for file in sorted(payload.iterdir()):
            print(hashlib.sha256(file.read_bytes()).hexdigest(), file.name)
        payload.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    stage(parser.parse_args().output)
