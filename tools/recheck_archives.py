"""Run current packed-Galaxy checks on an immutable batch without compiling it again."""

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import csv
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import subprocess
import sys
from tempfile import NamedTemporaryFile
from time import perf_counter

from compare_scenario_reports import compare_files, read_evidence, review_counts

TOOLS = Path(__file__).resolve().parent
SRC = TOOLS.parent / "src"
COLUMNS = ("map", "revision", "report", "sha256", "archive", "archive_sha256", "buildSeconds", "verifySeconds")


def digest(path):
    result = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(chunk)
    return result.hexdigest()


def verify(archive, report, env=None, previous=None):
    """Use a fresh process for each map so that AST globals never leak between jobs."""
    command = [sys.executable, TOOLS / "check_compiled.py", archive, report]
    if previous is not None:
        command.extend(["--previous", previous])
    check = subprocess.run(command, cwd=SRC, env=env, capture_output=True)
    if check.returncode:
        raise ValueError(check.stderr.decode("utf-8", errors="replace").strip()
                         or f"Verifier exited with {check.returncode}")
    return json.loads(check.stdout)


def pairs(manifest):
    # Reuse field and relationship validation. A mixed revision is meaningful
    # for exploratory comparisons, never for a single release batch.
    inventories, _ = read_evidence(manifest)
    if len({rev for rev, _, _ in inventories.values()}) != 1:
        raise ValueError("Mixed revisions in the archive batch")
    seen = set()
    with manifest.open(encoding="utf-8-sig", newline="") as stream:
        for row in csv.DictReader(stream):
            name = row["map"].strip()
            if not row.get("archive") or not row.get("archive_sha256"):
                raise ValueError(f"{name}: missing archive identity")
            report, archive = ((manifest.parent / row[key]).resolve(strict=True)
                               for key in ("report", "archive"))
            if (not archive.is_file() or archive.suffix.lower() != ".sc2map" or
                    report in seen or archive in seen or report == archive):
                raise ValueError(f"{name}: expected a distinct packed map and report")
            seen.update((report, archive))
            yield name, report, archive, row["sha256"].lower(), row["archive_sha256"].lower()


def baseline_reports(baseline, names):
    """Match by map identity. A prior build may use a different worker order."""
    inventories, _ = read_evidence(baseline)
    missing = set(inventories).symmetric_difference(names)
    if missing:
        raise ValueError(f"Different baseline map set: {sorted(missing)}")
    with baseline.open(encoding="utf-8-sig", newline="") as stream:
        return {r["map"].strip(): (baseline.parent / r["report"]).resolve()
                for r in csv.DictReader(stream)}


def prioritize(tasks, manifest, column):
    # Longest first avoids leaving a large map queued behind many small ones.
    # Older, report-only manifests have no timings. Retain their input order.
    costs = {}
    with manifest.open(encoding="utf-8-sig", newline="") as stream:
        for record in csv.DictReader(stream):
            cost = float(record.get(column) or 0)
            if not math.isfinite(cost) or cost < 0:
                raise ValueError(f"Invalid {column} for {record['map']}")
            costs[record["map"].strip()] = cost
    return sorted(tasks, key=lambda task: -costs[task[0]])


def compare_baseline(baseline, manifest, *, verified=None):
    changes = compare_files(baseline, manifest)
    issues = review_counts(changes)
    if issues:
        raise ValueError(f"Baseline regressions: {dict(issues)}")
    for item in changes["ui_changes"]:
        if item["migrated_to"]!="ScalarWidgetFactory":
            continue
        name, field = item["map"], item["path"]
        receipt = (verified or {}).get(name, {})
        if receipt.get("verifiedPriorClaims", []).count(field)!=1:
            raise ValueError(f"{name}: missing packed assignment verification for {field}")
    return changes["maps"]


def recheck(name, report, archive, report_hash, archive_hash, previous=None):
    def validate():
        if digest(archive) != archive_hash or digest(report) != report_hash:
            raise ValueError("archive or report digest mismatch")

    validate()
    start = perf_counter()
    evidence = verify(archive, report, previous=previous) if previous else verify(archive, report)
    elapsed = round(perf_counter() - start, 2)
    validate()
    print(name, evidence["Partial"], "Partial", elapsed, "verification seconds", flush=True)
    return dict(map=name, sha256=report_hash, archive_sha256=archive_hash,
                verifySeconds=elapsed, evidence=evidence)


class BatchError(RuntimeError):
    """Preserve successful work without reporting the full run as successful."""

    def __init__(self, results, errors):
        super().__init__("\n".join(f"{key} {errors[key]}" for key in sorted(errors)))
        self.completed = tuple(results)
        self.failed = tuple(sorted(errors))


def checked_jobs(tasks, worker, jobs):
    if not tasks or not 1 <= jobs <= 3:
        raise ValueError("Choose maps and one to three workers")
    results, errors = [], {}
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        active = {pool.submit(worker, *args): name for name, args in tasks}
        for future in as_completed(active):
            try:
                results.append(future.result())
            except Exception as exc:
                errors[active[future]] = str(exc)
    if errors:
        raise BatchError(results, errors)
    return results


def batch(manifest, output, jobs=3, *, baseline=None):
    if output.exists():
        raise FileExistsError(output)
    started = perf_counter()
    original = digest(manifest)
    tasks = [(item[0], item) for item in pairs(manifest)]
    baseline_hash = None
    if baseline:
        baseline_hash = digest(baseline)
        previous = baseline_reports(baseline, [name for name, _ in tasks])
        tasks = [(name, (*args, previous[name])) for name, args in tasks]
    rows = checked_jobs(prioritize(tasks, manifest, "verifySeconds"), recheck, jobs)
    if digest(manifest) != original:
        raise ValueError("Manifest changed during verification")
    result = dict(manifest_sha256=original, maps=sorted(rows, key=lambda row: row["map"]),
                  wallSeconds=round(perf_counter() - started, 2))
    if baseline:
        result["comparison"] = compare_baseline(baseline, manifest,
            verified={row["map"]:row["evidence"] for row in rows})
        if digest(baseline) != baseline_hash:
            raise ValueError("Baseline changed during verification")
        result["baseline_sha256"] = baseline_hash
    # A hard link publishes a fully written file, and can never replace an
    # existing receipt even if another run used the same output concurrently.
    with NamedTemporaryFile(dir=output.parent, delete=False) as pending:
        path = Path(pending.name)
    try:
        path.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        os.link(path, output)
    finally:
        path.unlink(missing_ok=True)
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("manifest", type=Path)
    cli.add_argument("--out", type=Path, required=True)
    cli.add_argument("--jobs", type=int, default=3)
    cli.add_argument("--baseline", type=Path, help="Require all earlier fields and verify migrated writers")
    args = cli.parse_args()
    receipt = batch(args.manifest, args.out, args.jobs, baseline=args.baseline)
    print(len(receipt["maps"]), "archives verified in", receipt["wallSeconds"], "seconds")
