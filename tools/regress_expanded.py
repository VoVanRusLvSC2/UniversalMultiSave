"""Rebuild pinned local archives with the native Expanded CLI and audit field identities."""
import argparse
import csv
import hashlib
import json
import os
import re
import shutil
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def inventory(suite, selected):
    with suite.open(encoding="utf-8-sig", newline="") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    keys = [row["ID"] for row in rows]
    if len(set(keys)) != len(keys) or not all(re.fullmatch(r"[0-9]+", k) for k in keys):
        raise ValueError("Expected distinct numeric case IDs")
    if set(selected) - set(keys):
        raise ValueError("Unknown map selection")
    if len(set(selected)) != len(selected):
        raise ValueError("Duplicate map selection")
    return [row for row in rows if not selected or row["ID"] in selected]


def audit(result, comparison, pinned):
    after = comparison["candidate"]
    counts = after["counts"]
    result.update(Fields=after["fields"], Partial=counts.get("Partial", 0))
    if after["fields"] <= 0 or sum(counts.values()) != after["fields"]:
        raise ValueError("Inconsistent candidate field count")
    if any(n for k, n in counts.items() if k not in ("Supported", "Partial")):
        raise ValueError("Rejected field in candidate")
    if pinned:
        delta = comparison["transitions"]
        keys = ("resolved", "missing", "downgraded", "additionalPartial")
        result.update({k: delta.get(k, 0) for k in keys})
        if any(result[k] for k in keys[1:]):
            raise ValueError("Field regression")
        before = comparison["reference"]
        if (before["counts"].get("Partial", 0) != result["Partial"] + result["resolved"]
                or before["fields"] + delta.get("additionalOther", 0) != result["Fields"]):
            raise ValueError("Inconsistent field transitions")


def verified_report(folder, row):
    work = folder / row["ID"]
    result = json.loads((work / "case.json").read_text(encoding="utf-8"))
    if result["ID"] != row["ID"] or result["Status"] != "Verified":
        raise ValueError(f"Unverified case {work}")
    if digest(work / "Input.SC2Map") != row["SHA256"]:
        raise ValueError(f"Different source map in {work}")
    report = (folder / result["Report"]).resolve()
    if not report.is_relative_to(work.resolve()) or digest(report) != result["SHA256"]:
        raise ValueError(f"Report mismatch in {work}")
    return report


def compare_runs(rows, previous, current, cli):
    fields = remaining = resolved = 0
    for row in rows:
        before = verified_report(previous, row)
        after = verified_report(current, row)
        raw = subprocess.check_output([cli, "--compare-reports", before, after], encoding="utf-8")
        result = {}
        try:
            audit(result, json.loads(raw), True)
        except ValueError as exc:
            raise ValueError(f"Case {row['ID']} {row['Map']}: {exc}") from exc
        fields += result["Fields"]
        remaining += result["Partial"]
        resolved += result["resolved"]
    return dict(maps=len(rows), fields=fields, remaining=remaining, resolved=resolved)


def run_case(row, folder, cli, assets, suite):
    key = row["ID"]
    work = folder / key
    work.mkdir()
    result = dict(ID=key, Map=row["Map"], Group=row["Group"], Status="Failed")
    env = dict(os.environ, TEMP=str(work), TMP=str(work), LOCALAPPDATA=str(work))

    def invoke(stage, *args):
        log = work / (stage + ".log")
        with log.open("wb") as stream:
            proc = subprocess.run([cli, *args], cwd=work, env=env, stdout=stream,
                                  stderr=subprocess.STDOUT, check=False)
        if proc.returncode:
            raise ValueError(f"{stage} failed ({proc.returncode}), see {log}")
        return log.read_text(encoding="utf-8")

    try:
        source = work / "Input.SC2Map"
        shutil.copyfile(suite.parent / row["Source"], source)
        if digest(source) != row["SHA256"]:
            raise ValueError("Map digest mismatch")
        adapter = ["--adapter", assets / "packer/sc2-mcp-archive.exe"]
        invoke("build", "--prepare", source, "--expanded", "--id", f"Regression_{key}",
               "--compiler-data", assets / "ums_scenario", "--runtime",
               assets / "UniversalMultiSave.SC2Mod", *adapter)
        game, = work.glob("Input_UMS*.SC2Map")
        invoke("startup", "--check-startup", game, *adapter)
        report, = (work / "UniversalMultiSave").rglob("report.tsv")
        ref = report
        if row["Reference"]:
            ref = suite.parent / row["Reference"]
            if digest(ref) != row["ReportSHA256"]:
                raise ValueError("Reference digest mismatch")
        comparison = json.loads(invoke("compare", "--compare-reports", ref, report))
        result.update(Report=str(report.relative_to(folder)), SHA256=digest(report))
        audit(result, comparison, bool(row["Reference"]))
        result["Status"] = "Verified"
    except (OSError, ValueError, KeyError) as error:
        result["Error"] = str(error)
    (work / "case.json").write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
    print(key, result["Status"], result.get("Partial", ""), flush=True)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--ids", nargs="+", default=[])
    parser.add_argument("--compare-to", type=Path,
                        help="Audit an existing destination against a previous verified run")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--cli", type=Path, default=ROOT / "target/release/ums-map.exe")
    args = parser.parse_args()
    suite = args.suite.resolve()
    rows = inventory(suite, args.ids)
    if not rows or args.jobs < 1:
        parser.error("Select at least one map and one worker")
    folder = args.destination.resolve()
    if args.compare_to:
        totals = compare_runs(rows, args.compare_to.resolve(), folder, args.cli.resolve())
        print(json.dumps(totals))
        return 0
    folder.mkdir(parents=True)
    cli = folder / "ums-map.exe"
    shutil.copyfile(args.cli, cli)
    assets = folder / "assets"
    for name in ("packer", "UniversalMultiSave.SC2Mod", "ums_scenario"):
        shutil.copytree(ROOT / "src" / name, assets / name,
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyd"))
    files = {f.relative_to(assets).as_posix(): digest(f)
             for f in sorted(assets.rglob("*")) if f.is_file()}
    (folder / "inputs.json").write_text(json.dumps(
        dict(binary=digest(cli), suite=digest(suite), assets=files, maps=rows),
        ensure_ascii=False, indent=2), encoding="utf-8")
    with ThreadPoolExecutor(args.jobs) as pool:
        results = list(pool.map(lambda row: run_case(row, folder, cli, assets, suite), rows))
    with (folder / "summary.tsv").open("w", encoding="utf-8-sig", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(dict.fromkeys(k for r in results for k in r)),
                                delimiter="\t")
        writer.writeheader()
        writer.writerows(results)
    return int(any(r["Status"] != "Verified" for r in results))


if __name__ == "__main__":
    raise SystemExit(main())
