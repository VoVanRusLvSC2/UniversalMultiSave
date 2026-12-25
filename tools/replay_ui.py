"""Replay packed checks on existing builds. This does not test new generator output."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
from time import monotonic

from ui_batches import inventory, batches, regression_order


def select(groups, routes):
    """Cover both whole-field and concrete-cell routes, once per family."""
    matched = set()
    subset = []
    for group in groups:
        names = set(group["field_routes"])
        for pattern in group["cell_routes"]:
            names.update(pattern)
        if names & routes:
            matched.update(names & routes)
            subset.append(group)
    if routes - matched:
        raise ValueError(f"No partial UI evidence for {sorted(routes - matched)}")
    return list(regression_order(subset))


def replay(manifest, folder, routes, inspect):
    groups = list(batches(inventory(manifest)))
    with manifest.open(encoding="utf-8-sig", newline="") as stream:
        records = {r["map"].strip(): r for r in csv.DictReader(stream)}
    if not records:
        raise ValueError("Empty manifest")
    names = select(groups, routes) if routes else sorted(records)
    for name in names:
        row = records[name]
        report = manifest.parent / row["report"]
        archive = folder / (name + "_UMS.SC2Map")
        if archive.resolve().parent != folder.resolve():
            raise ValueError("Invalid archive path")
        start = monotonic()
        result = dict(map=name, revision=row["revision"], report_sha256=row["sha256"])
        try:
            with archive.open("rb") as stream:
                result["archive_sha256"] = hashlib.file_digest(stream, "sha256").hexdigest()
            result["checks"] = inspect(archive, report)
        except Exception as exc:
            result["error"] = f"{type(exc).__name__}: {exc}"
        result["seconds"] = round(monotonic()-start, 2)
        yield result


if __name__ == "__main__":
    from check_compiled import inspect
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("manifest", type=Path)
    cli.add_argument("folder", type=Path)
    cli.add_argument("--route", action="append", default=[], help="Limit to representative partial UI families")
    args = cli.parse_args()
    failed = False
    for result in replay(args.manifest, args.folder, set(args.route), inspect):
        print(json.dumps(result), flush=True)
        failed |= "error" in result
    raise SystemExit(int(failed))
