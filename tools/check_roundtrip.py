"""Remove UMS from temporary packed copies and compare every original component."""

import argparse
from concurrent.futures import ProcessPoolExecutor
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

from recheck_archives import SRC, digest, pairs


def components(root):
    # MPQ entry names are case insensitive. Reject aliases instead of
    # letting one file silently replace another in the comparison.
    result = {}
    for path in root.rglob("*"):
        if path.is_file():
            key = path.relative_to(root).as_posix().casefold()
            if key in result:
                raise ValueError(f"Duplicate component: {key}")
            result[key] = digest(path)
    if not result:
        raise ValueError("Empty map")
    return result


def compare(original, restored):
    before, after = components(original), components(restored)
    if before != after:
        missing = sorted(before.keys() - after.keys())
        extra = sorted(after.keys() - before.keys())
        changed = sorted(k for k in before.keys() & after.keys() if before[k] != after[k])
        raise ValueError(f"Missing {missing}, extra {extra}, changed {changed}")
    return dict(components=len(before), triggers="triggers" in before,
                script="mapscript.galaxy" in before)


def roundtrip(task):
    name, source, report, archive, report_hash, archive_hash = task
    if str(SRC) not in sys.path:
        sys.path.insert(0, str(SRC))
    from setup_ums import remove_ums
    from map_io.archive import stage_map

    with TemporaryDirectory() as work:
        root = Path(work)
        copy = root / "Input.SC2Map"
        shutil.copyfile(archive, copy)
        if digest(copy) != archive_hash or digest(report) != report_hash:
            raise ValueError(f"{name}: mismatched archive or report")
        # No writes alongside the original or the distributed game copy.
        restored = remove_ums(copy, report.with_name("recovery.zip"))
        stage_map(source, root / "original")
        stage_map(restored, root / "restored")
        if digest(copy) != archive_hash or digest(archive) != archive_hash:
            raise ValueError(f"{name}: game copy changed during removal")
        try:
            return dict(map=name, **compare(root / "original", root / "restored"))
        except ValueError as exc:
            raise ValueError(f"{name}: {exc}") from exc


def batch(manifest, originals, jobs):
    start = perf_counter()
    fingerprint = digest(manifest)
    tasks = []
    for name, *pair in pairs(manifest):
        source = (originals / (name + ".SC2Map")).resolve(strict=True)
        if source.parent != originals.resolve() or source.stem != name:
            raise ValueError(f"Unexpected source map {name}")
        tasks.append((name, source, *pair))
    if not tasks or not 1 <= jobs <= 3:
        raise ValueError("Choose maps and one to three workers")
    # Archive libraries and temporary state are private to each process.
    with ProcessPoolExecutor(max_workers=jobs) as pool:
        results = list(pool.map(roundtrip, tasks))
    if digest(manifest) != fingerprint:
        raise ValueError("Manifest changed during comparison")
    return dict(manifest_sha256=fingerprint, maps=results, wallSeconds=round(perf_counter()-start, 2))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("manifest", type=Path)
    cli.add_argument("originals", type=Path, help="Directory holding the original SC2Map files or folders")
    cli.add_argument("--jobs", type=int, choices=(1, 2, 3), default=3)
    args = cli.parse_args()
    print(json.dumps(batch(args.manifest, args.originals, args.jobs), indent=2))
