"""Inspect the missing proofs for each typed control without changing the report."""
import argparse
import csv
from collections import Counter
from pathlib import Path

from compare_scenario_reports import read_evidence


def proof_columns(parent, facts):
    """Report evidence independently. An absent event record cannot prove no events."""
    if "CheckedRoute49" in facts:
        properties, events = "checked + flags + layout", "checked callback"
    elif "Decoration49" in facts:
        properties, events = "stock journal + flags + layout", "closed decorative uses"
    else:
        properties = "flags + layout only"
        events = ("selection route" if "ClickSelection48" in facts else
                  "click route" if "ClickRoute48" in facts else "unresolved")
    return ("split factory" if facts.get("SplitChild48") == parent else "unresolved",
            "owner checked", "geometry checked", properties, events,
            "prior instances" if "Displaced48" in facts else "no displacement record",
            "mixed" if "CellRange48" in facts else "single")


def inventory(manifest):
    maps, mechanisms = read_evidence(manifest)
    for name, (_, _, fields) in sorted(maps.items()):
        entries = mechanisms[name]
        by_path = {}
        for (mechanism, kind, path, owner), count in entries.items():
            if kind == "Control":
                by_path.setdefault(path, {})[mechanism] = owner
        for path, facts in sorted(by_path.items()):
            if "LiveControl48" not in facts:
                continue
            parent = facts["LiveControl48"]
            state, reason = fields["Control", path]
            if facts.get("LiveOwnerCheck") != parent or "StockPosition" not in facts:
                raise ValueError(f"{name} {path} lacks owner or geometry checks")
            if "CheckedRoute49" in facts:
                if state != "Supported" or facts.get("SplitChild48") != parent:
                    raise ValueError(f"{name} {path} inconsistent checkbox profile")
                gap = "Verified checkbox route"
            elif "Decoration49" in facts:
                if state != "Supported" or facts.get("SplitChild48") != parent:
                    raise ValueError(f"{name} {path} inconsistent decoration profile")
                gap = "Verified decoration route"
            elif "Displaced48" in facts:
                gap = "Prior instance and references"
            elif "SplitChild48" not in facts:
                gap = "Prove independent window reconstruction"
            elif "ClickRoute48" in facts or "ClickSelection48" in facts:
                gap = "Interactive property and event replay"
            else:
                gap = "Close property and alias use set"
            yield name, path, parent, state, gap, reason, *proof_columns(parent, facts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    rows = list(inventory(args.manifest))
    with args.output.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t")
        writer.writerow(["map", "path", "parent", "status", "next check", "reason",
                         "window", "binding", "placement", "properties", "events", "history", "type"])
        writer.writerows(rows)
    print(len(rows), Counter(r[4] for r in rows))

    # Group by actual shared owner. Never add overlapping proof counts.
    groups = Counter((r[0],r[2]) for r in rows if r[3] == "Partial" and r[6] == "unresolved")
    print("Largest unresolved window families", groups.most_common(5))
