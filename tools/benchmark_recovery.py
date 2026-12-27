"""Measure isolated fresh and incremental builds without touching the input map."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from time import perf_counter

import mpyq


SRC = Path(__file__).resolve().parents[1] / "src"


def fingerprint(game, storage):
    reports = list(storage.rglob("report.tsv"))
    if len(reports) != 1:
        raise ValueError(f"Expected one published report, found {len(reports)}")
    output = {"report": sha256(reports[0].read_bytes()).hexdigest()}
    with game.open("rb") as stream:
        archive = mpyq.MPQArchive(stream)
        for part in ("MapScript.galaxy", "Triggers"):
            data = archive.read_file(part)
            if not data:
                raise ValueError(f"Missing {part} in {game.name}")
            output[part] = sha256(data).hexdigest()
    return output


def measure(source, root):
    baseline = None
    for mode in ("off", "cold", "warm"):
        folder = root / mode
        folder.mkdir()
        target = folder / source.name
        storage = folder / "local"
        (shutil.copytree if source.is_dir() else shutil.copyfile)(source, target)
        env = dict(os.environ, LOCALAPPDATA=str(storage), PYTHONUTF8="1",
                   UMS_AST_CACHE="off" if mode == "off" else str(root / "reuse"))
        start = perf_counter()
        subprocess.run([sys.executable, str(SRC / "setup_ums.py"), "--prepare",
                        str(target), "--id", "CacheBenchmark"], cwd=SRC, env=env, check=True,
                       stdout=subprocess.DEVNULL)
        duration = perf_counter() - start
        # The input archive is intentionally untouched. Inspect only the copy.
        game = folder / (target.stem + "_UMS.SC2Map")
        hashes = fingerprint(game, storage)
        if baseline is None:
            baseline = hashes
        if hashes != baseline:
            raise ValueError(f"{mode} changed {[k for k in hashes if hashes[k] != baseline[k]]}")
        print(json.dumps(dict(mode=mode, seconds=round(duration, 3), digests=hashes)), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("map", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="ums-benchmark-") as work:
        measure(args.map.resolve(strict=True), Path(work))
