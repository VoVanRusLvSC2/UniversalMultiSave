"""Group partial UI fields by recovery route and select a fast regression set.

Counts are fields, not cells or defects. A literal cell contributes evidence
to its array, never a proof for its siblings. The full manifest remains the
release gate, including maps with no partial UI fields.
"""
import argparse
from collections import Counter, defaultdict
import json
from itertools import islice
from pathlib import Path
import re

from compare_scenario_reports import read_evidence


def shape(path):
    return re.sub(r"\[(?:i)?\d+\]", "[]", path)


def inventory(manifest):
    registry = {}
    maps, mechanisms = read_evidence(manifest, objects=registry)
    if len({rev for rev, _, _ in maps.values()}) != 1:
        raise ValueError("Mixed build revisions")
    groups = defaultdict(list)
    for name, (_, _, fields) in sorted(maps.items()):
        # Match exact keys first. Expand an indexed report field only when
        # its shape has a unique dynamic owner in the same map and category.
        dynamic = defaultdict(list)
        for kind, field in fields:
            if re.search(r"\[i\d+\]", field):
                dynamic[kind, shape(field)].append(field)
        routes = defaultdict(lambda: defaultdict(set))
        for route, kind, field, owner in mechanisms[name]:
            if kind not in ("Dialog", "Control"):
                continue
            target = field
            if (kind, field) not in fields:
                keys = dynamic[kind, shape(field)]
                if len(keys) != 1:
                    continue
                target = keys[0]
            routes[kind, target][field].add(route)
        for (kind, field), (verdict, reason) in sorted(fields.items()):
            if kind not in ("Dialog", "Control") or verdict != "Partial":
                continue
            cells = routes[kind, field]
            direct = tuple(sorted(cells.get(field, ())))
            # A report without dedicated mechanism rows can still distinguish
            # e.g. stock templates from unowned controls. Keep the original
            # explanation as the conservative fallback for unknown routes.
            if not direct and not cells:
                label = reason.split(".", 1)[0]
                direct = ("report: " + label,)
            # Keep mixed cell strategies distinct from one uniform array.
            patterns = {tuple(sorted(v)) for k, v in cells.items() if k != field}
            groups[kind, direct, tuple(sorted(patterns))].append({
                "map": name, "field": field, "reason": reason,
                "stage": registry.get((name, kind, field), {}).get("stage") or "unreported",
                "evidence": registry.get((name, kind, field), {}),
                "cells": {k: sorted(v) for k, v in sorted(cells.items()) if k != field},
            })
    return groups


def batches(groups):
    for (kind, direct, patterns), items in sorted(groups.items(), key=lambda pair: (-len(pair[1]), pair[0])):
        counts = Counter(item["map"] for item in items)
        yield {"kind": kind, "field_routes": direct, "cell_routes": patterns,
               "fields": len(items), "maps": dict(counts.most_common()), "items": items}


def regression_order(rows, *, prefer_density=False):
    """Cover each route family once, preferring the largest uncovered groups."""
    pending = list(rows)
    while pending:
        scores = Counter()
        for row in pending:
            for name in row["maps"]:
                scores[name] += row["fields"]
        # A tiny example and a heavily reused route can have identical
        # group coverage. Exercise more concrete fields on a tie.
        density = Counter()
        if prefer_density:
            for row in pending:
                density.update(row["maps"])
        chosen = min(scores, key=lambda name: (-scores[name], -density[name], name))
        yield chosen
        pending = [row for row in pending if chosen not in row["maps"]]


def evidence_groups(rows):
    """Split identical runtime routes at the first missing AST fact.

    Keep original route indices for drill-down. Never attribute facts from
    an adjacent cell or a different map to a field without its own record.
    """
    for index, row in enumerate(rows):
        stages = defaultdict(Counter)
        for item in row["items"]:
            stages[item["stage"]][item["map"]] += 1
        for stage, counts in sorted(stages.items()):
            yield {"group": index, "kind": row["kind"], "stage": stage,
                   "fields": sum(counts.values()), "maps": dict(sorted(counts.items()))}


def first_wave(groups, width=3):
    """Select representative routes for a bounded first batch.

    Weights guide ordering only. Only fields on the chosen maps can be
    exercised by the batch. The remaining fields still need a full build.
    """
    chosen = list(islice(regression_order(groups, prefer_density=True), width))
    counts = [sum(group["maps"].get(name, 0) for name in chosen) for group in groups]
    return {"maps": chosen, "fields_on_maps": sum(counts),
            "groups_represented": sum(n > 0 for n in counts), "groups_total": len(groups)}


def investigation_keys(groups):
    """Group fields by the same observed cursor or escape across recovery routes.

    One declaration contributes once, even if a loop performs many reads.
    Keep mixed predecessor sets together so no individual call gets credit
    for solving a whole array.
    """
    grouped = defaultdict(list)
    for i, group in enumerate(groups):
        for item in group["items"]:
            evidence = item["evidence"]
            branch = item["stage"]
            reads = evidence.get("unclaimed_reads", ())
            if reads and all(r["previous"] for r in reads):
                key = ("cursor", tuple(sorted({(r["previous"],r["before_wait"]) for r in reads})))
            elif evidence.get("escapes"):
                key = ("escape", tuple(sorted(set(evidence["escapes"]))))
            elif evidence.get("cursor_failures") and len(evidence["cursor_failures"]) == len(evidence.get("untyped_sites", ())):
                key = ("flow", tuple(sorted({(r["reason"],r["operation"]) for r in evidence["cursor_failures"]})))
            elif evidence.get("untyped_sites") and all(r for _,r in evidence["untyped_sites"]):
                key = ("candidate", tuple(sorted({tuple(routes) for _,routes in evidence["untyped_sites"]})))
            elif (evidence.get("factory_origins") and
                  len(evidence["factory_origins"]) == len(evidence.get("untyped_sites", ()))):
                # Source locations stay on each field. Sharing a codec does
                # not require two maps to invoke it on the same line.
                key = ("constructor", tuple(sorted({
                    (origin["factory"], origin["declared"] or origin["inferred"])
                    for origin in evidence["factory_origins"]
                })))
            else:
                key = ("route", i)
            grouped[group["kind"],branch,key].append((i,item))
    for (kind, stage, (category, key)), entries in grouped.items():
        counts = Counter(item["map"] for _,item in entries)
        yield {"kind":kind, "stage":stage, "basis":category, "key":key,
               "fields":len(entries), "maps":dict(sorted(counts.items())),
               "routes":sorted({i for i,_ in entries}),
               "members":[[item["map"],item["field"]] for _,item in entries]}


def plan(manifest):
    rows = list(batches(inventory(manifest)))
    investigations = sorted(investigation_keys(rows), key=lambda r: -r["fields"])
    gaps = list(evidence_groups(rows))
    by_stage = defaultdict(list)
    for group in gaps:
        by_stage[group["kind"], group["stage"]].append(group)
    stages = [{"kind": kind, "stage": stage, "fields": sum(g["fields"] for g in groups),
               "first_batch": first_wave(groups), "routes": [g["group"] for g in groups]}
              for (kind, stage), groups in sorted(by_stage.items())]
    return {"partial_ui": sum(row["fields"] for row in rows),
            "smoke_maps": list(regression_order(rows)), "groups": rows,
            "first_batch": first_wave(gaps),
            "investigations": investigations, "sample": first_wave(investigations),
            "stages": sorted(stages, key=lambda item: -item["fields"])}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("manifest", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    data = plan(args.manifest)
    args.output.write_text(json.dumps(data, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    print(data["partial_ui"], "partial UI fields in", len(data["groups"]), "route families")
    print("By route and AST evidence", data["first_batch"])
    print("By shared evidence", data["sample"])
    print("First pass by route", *data["smoke_maps"])
