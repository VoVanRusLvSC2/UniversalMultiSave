"""Prepare and verify isolated QA copies, publishing a manifest only for a complete batch."""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import csv
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from time import perf_counter

from compare_scenario_reports import read_evidence

TOOLS = Path(__file__).resolve().parent
SRC = TOOLS.parent / "src"


def plan(inputs, prefix):
    jobs = {}
    for item in inputs:
        source = item.resolve(strict=True)
        if source.suffix.lower() != ".sc2map" or source.stem.casefold() in jobs:
            raise ValueError(f"Expected distinct map names, got {item}")
        key = source.stem
        # The revision is metadata. Changing the bank name on every build
        # needlessly changes generated source and invalidates syntax queries.
        ident = prefix + sha256(key.encode()).hexdigest()[:16]
        jobs[key.casefold()] = (source, key, ident)
    return list(jobs.values())


def run(job, root, cache):
    source, key, ident = job
    folder = root / key
    folder.mkdir()
    target = folder / source.name
    local = folder / "local"
    (shutil.copytree if source.is_dir() else shutil.copyfile)(source, target)
    env = dict(os.environ, UMS_AST_CACHE=str(cache), LOCALAPPDATA=str(local), PYTHONUTF8="1")
    start = perf_counter()
    with (folder / "build.log").open("wb") as log:
        subprocess.run([sys.executable, SRC / "setup_ums.py", "--prepare", target, "--id", ident],
                       cwd=SRC, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    built = perf_counter()
    report, = local.rglob("report.tsv")
    archive = folder / (key + "_UMS.SC2Map")
    with (folder / "verify.log").open("wb") as log:
        checked = subprocess.run([sys.executable, TOOLS / "check_compiled.py", archive, report],
                                 cwd=SRC, env=env, stdout=subprocess.PIPE, stderr=log, check=True)
    evidence = json.loads(checked.stdout)
    evidence.update(buildSeconds=round(built-start,2), verifySeconds=round(perf_counter()-built,2))
    (folder / "check.json").write_text(json.dumps(evidence, indent=2), encoding="utf-8")
    print(key, evidence["Partial"], "Partial", evidence["buildSeconds"], "build seconds", flush=True)
    return key, report.relative_to(root), sha256(report.read_bytes()).hexdigest()


def batch(inputs, root, cache, jobs=3, prefix="QA"):
    tasks = plan(inputs, prefix)
    if not tasks or not 1<=jobs<=3:
        raise ValueError("Choose maps and one to three workers")
    if any(root.is_relative_to(src) or cache.is_relative_to(src) for src, _, _ in tasks):
        raise ValueError("Keep output and cache outside the input maps")
    root.mkdir(parents=True, exist_ok=False)
    rows = []
    errors = []
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        # A verifier occupies the same worker as its builder. Never run
        # three extra memory-intensive checks alongside three compilations.
        active = {pool.submit(run, task, root, cache):task[1] for task in tasks}
        for future in as_completed(active):
            try:
                rows.append(future.result())
            except Exception as exc:
                errors.append(f"{active[future]} {exc}")
    if errors:
        raise RuntimeError("\n".join(errors))
    manifest = root / "pending.csv"
    with manifest.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(["map","revision","report","sha256"])
        for key, path, digest in sorted(rows):
            writer.writerow([key,root.name,path,digest])
    read_evidence(manifest)
    manifest.replace(root / "manifest.csv")


if __name__=="__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("maps", type=Path, nargs="+")
    cli.add_argument("--out", type=Path, required=True)
    cli.add_argument("--cache", type=Path, required=True)
    cli.add_argument("--jobs", type=int, default=3)
    args = cli.parse_args()
    batch(args.maps, args.out.resolve(), args.cache.resolve(), args.jobs)
