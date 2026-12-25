"""Group partial UI fields by recovery route and select a fast regression set.

Counts are fields, not cells or defects. A literal cell contributes evidence
to its array, never a proof for its siblings. The full manifest remains the
release gate, including maps with no partial UI fields.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re

from compare_scenario_reports import read_evidence


def shape(path):
    return re.sub(r"\[(?:i)?\d+\]", "[]", path)


def inventory(manifest):
    maps, mechanisms = read_evidence(manifest)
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
                "cells": {k: sorted(v) for k, v in sorted(cells.items()) if k != field},
            })
    return groups


def batches(groups):
    for (kind, direct, patterns), items in sorted(groups.items(), key=lambda pair: (-len(pair[1]), pair[0])):
        counts = Counter(item["map"] for item in items)
        yield {"kind": kind, "field_routes": direct, "cell_routes": patterns,
               "fields": len(items), "maps": dict(counts.most_common()), "items": items}


def regression_order(rows):
    """Cover each route family once, preferring the largest uncovered groups."""
    pending = list(rows)
    while pending:
        scores = Counter()
        for row in pending:
            for name in row["maps"]:
                scores[name] += row["fields"]
        chosen = min(scores, key=lambda name: (-scores[name], name))
        yield chosen
        pending = [row for row in pending if chosen not in row["maps"]]


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("manifest", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    groups = list(batches(inventory(args.manifest)))
    data = {"partial_ui": sum(row["fields"] for row in groups),
            "smoke_maps": list(regression_order(groups)), "groups": groups}
    args.output.write_text(json.dumps(data, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    print(data["partial_ui"], "partial UI fields in", len(groups), "route families")
    print("First pass", *data["smoke_maps"])
