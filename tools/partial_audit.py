"""Group recovery gaps across digest-checked reports without changing verdicts."""
import argparse
import csv
import json
from collections import Counter, defaultdict
from pathlib import Path

from compare_scenario_reports import read_evidence


def family(reason):
    for prefix in ("AST registered instances", "Existing control", "Existing window",
                   "Shared constructor", "UI-only builder", "Recreate under"):
        if reason.startswith(prefix):
            return prefix
    if reason.startswith("Recreate c_triggerControl"):
        return "Typed control"
    return reason.split(". ")[0]


def audit(manifest, output):
    registry = {}
    reports, evidence = read_evidence(manifest, objects=registry)
    groups = defaultdict(Counter)
    counts = {}
    stages = defaultdict(Counter)
    with output.with_suffix(".tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t")
        writer.writerow(["map", "kind", "field", "family", "reason", "evidence"])
        for name, (_, _, fields) in sorted(reports.items()):
            routes = defaultdict(list)
            for (mechanism, kind, field, owner), weight in evidence[name].items():
                routes[kind, field].append([mechanism, owner, weight])
            counts[name] = Counter(state for state, _ in fields.values())
            for (kind, field), (state, reason) in sorted(fields.items()):
                if state != "Partial":
                    continue
                if (name,kind,field) in registry:
                    data = registry[name,kind,field]
                    stages[kind, data["stage"]][name] += 1
                group = family(reason)
                groups[kind, group][name] += 1
                writer.writerow([name, kind, field, group, reason,
                                 json.dumps(sorted(routes[kind, field]), ensure_ascii=False)])
    rows = [dict(kind=k, reason=r, maps=c, total=sum(c.values()))
            for (k, r), c in groups.items()]
    rows.sort(key=lambda row: -row["total"])
    output.with_suffix(".json").write_text(json.dumps(
        dict(counts=counts, groups=rows, object_evidence=[
            dict(kind=k, stage=stage, maps=counts, total=sum(counts.values()))
            for (k, stage), counts in sorted(stages.items())]), indent=2, ensure_ascii=False), encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    audit(args.manifest, args.output)
