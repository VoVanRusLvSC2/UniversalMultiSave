"""Prepare and verify isolated QA copies, publishing a manifest only for a complete batch."""
import argparse
import csv
from functools import partial
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from time import perf_counter

from recheck_archives import (BatchError, COLUMNS, baseline_reports, checked_jobs, compare_baseline,
                              digest, pairs, prioritize, verify)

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


def run(job, root, cache, previous=None, *, executable=None):
    source, key, ident = job
    folder = root / key
    folder.mkdir()
    target = folder / source.name
    local = folder / "local"
    (shutil.copytree if source.is_dir() else shutil.copyfile)(source, target)
    env = dict(os.environ, UMS_AST_CACHE=str(cache), LOCALAPPDATA=str(local), PYTHONUTF8="1")
    # A frozen build must find its own extension and data files. Keep the
    # development environment for the independent verifier only.
    compiler_env = env.copy()
    command = [sys.executable, SRC / "setup_ums.py"]
    cwd = SRC
    if executable is not None:
        compiler_env.pop("PYTHONPATH", None)
        compiler_env.pop("PYTHONHOME", None)
        command = [executable]
        cwd = folder
    start = perf_counter()
    with (folder / "build.log").open("wb") as log:
        subprocess.run([*command, "--prepare", target, "--id", ident],
                       cwd=cwd, env=compiler_env, stdout=log, stderr=subprocess.STDOUT, check=True)
    built = perf_counter()
    report, = local.rglob("report.tsv")
    archive = folder / (key + "_UMS.SC2Map")
    report_hash, archive_hash = digest(report), digest(archive)
    try:
        evidence = verify(archive, report, env, previous)
        if (report_hash, archive_hash) != (digest(report), digest(archive)):
            raise ValueError(f"{key}: files changed during verification")
    except Exception as exc:
        (folder / "verify.log").write_text(str(exc), encoding="utf-8")
        raise
    evidence.update(buildSeconds=round(built-start,2), verifySeconds=round(perf_counter()-built,2))
    (folder / "check.json").write_text(json.dumps(evidence, indent=2), encoding="utf-8")
    print(key, evidence["Partial"], "Partial", evidence["buildSeconds"], "build seconds", flush=True)
    return (key, report.relative_to(root), report_hash, archive.relative_to(root), archive_hash,
            evidence["buildSeconds"], evidence["verifySeconds"], evidence)


def write_receipts(root, rows):
    """Check all report and archive hashes before exposing any index."""
    manifest = root / "pending.csv"
    with manifest.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(COLUMNS)
        for key, *receipt, evidence in sorted(rows):
            writer.writerow([key, root.name, *receipt])
    for name, report, archive, report_hash, archive_hash in pairs(manifest):
        if digest(report) != report_hash or digest(archive) != archive_hash:
            raise ValueError(f"{name}: files changed after verification")
    return manifest


def batch(inputs, root, cache, jobs=3, prefix="QA", *, baseline=None, executable=None):
    worker = run
    if executable is not None:
        executable = executable.resolve(strict=True)
        if not executable.is_file():
            raise ValueError("Expected the packaged UMS executable")
        worker = partial(run, executable=executable)
    tasks = plan(inputs, prefix)
    if not tasks or not 1<=jobs<=3:
        raise ValueError("Choose maps and one to three workers")
    if any(root.is_relative_to(src) or cache.is_relative_to(src) for src, _, _ in tasks):
        raise ValueError("Keep output and cache outside the input maps")
    queue = [(task[1], (task, root, cache)) for task in tasks]
    if baseline:
        original = digest(baseline)
        previous = baseline_reports(baseline, [key for key, _ in queue])
        queue = [(key, (*args, previous[key])) for key, args in queue]
        queue = prioritize(queue, baseline, "buildSeconds")
    root.mkdir(parents=True, exist_ok=False)
    # Keep both stages on one worker to bound peak memory.
    try:
        rows = checked_jobs(queue, worker, jobs)
    except BatchError as exc:
        # A diagnostic subset is never a release manifest. A full baseline
        # comparison still requires the missing maps and their receipts.
        if exc.completed:
            subset = write_receipts(root, exc.completed)
            subset.replace(root / "verified-subset.csv")
        failed = set(exc.failed)
        retry = [str(source) for source, key, _ in tasks if key in failed]
        (root / "retry.json").write_text(json.dumps(retry, indent=2), encoding="utf-8")
        raise
    manifest = write_receipts(root, rows)
    if baseline:
        compare_baseline(baseline, manifest, verified={row[0]:row[-1] for row in rows})
        if digest(baseline) != original:
            raise ValueError("Baseline changed during build")
    manifest.replace(root / "manifest.csv")


if __name__=="__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("maps", type=Path, nargs="+")
    cli.add_argument("--out", type=Path, required=True)
    cli.add_argument("--cache", type=Path, required=True)
    cli.add_argument("--jobs", type=int, default=3)
    cli.add_argument("--baseline", type=Path, help="Check all previous fields and schedule slow maps first")
    cli.add_argument("--executable", type=Path, help="Build with a packaged wizard and verify independently from source")
    args = cli.parse_args()
    batch(args.maps, args.out.resolve(), args.cache.resolve(), args.jobs, baseline=args.baseline,
          executable=args.executable)
