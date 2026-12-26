"""Inspect the missing proofs for each typed control without changing the report."""
import argparse
import csv
from collections import Counter
from pathlib import Path

from compare_scenario_reports import read_evidence


def proof_columns(parent, facts):
    """Report evidence independently. An absent event record cannot prove no events."""
    if "BuilderControl49" in facts:
        properties = "builder journal + flags + layout"
        events = "checked callback" if "BuilderEvent49" in facts else "closed uses"
    elif "GraphControl49" in facts:
        properties = "projected journal + flags + layout"
        events = "checked click" if {"ClickRoute48", "LocalClick49", "IndexedClick49", "ReverseClick49", "ExcludedClick49", "PredicateClick49"} & facts.keys() else "closed uses"
    elif "CheckedRoute49" in facts:
        properties, events = "checked + flags + layout", "checked callback"
    elif "Decoration49" in facts:
        properties, events = "stock journal + flags + layout", "closed decorative uses"
    else:
        properties = "flags + layout only"
        events = ("selection route" if "ClickSelection48" in facts else
                  "click route" if "ClickRoute48" in facts else "unresolved")
    return ("builder factory" if "BuilderControl49" in facts else "projected factory" if "WindowEdge49" in facts else "split factory" if facts.get("SplitChild48") == parent else "unresolved",
            "owner checked", "geometry checked", properties, events,
            "prior instances" if "Displaced48" in facts else "no displacement record",
            "mixed" if "CellRange48" in facts else "single")


def inventory(manifest):
    maps, mechanisms = read_evidence(manifest)
    for name, (_, _, fields) in sorted(maps.items()):
        entries = mechanisms[name]
        by_path = {}
        dependencies = {}
        for (mechanism, kind, path, owner), count in entries.items():
            if kind == "Control":
                if mechanism == "CursorDependency49":
                    call, provider, _ = owner.split("\t")
                    if provider not in {"ambiguous", "unresolved"}:
                        dependencies.setdefault(path, set()).add(call)
                by_path.setdefault(path, {})[mechanism] = owner
        for path, facts in sorted(by_path.items()):
            if "LiveControl48" not in facts:
                continue
            parent = facts["LiveControl48"]
            state, reason = fields["Control", path]
            if facts.get("LiveOwnerCheck") != parent or "StockPosition" not in facts:
                raise ValueError(f"{name} {path} lacks owner or geometry checks")
            if "CursorStartup49" in facts:
                root, calls = facts["CursorStartup49"].split("\t")
                if (root != parent or facts.get("CursorGuard49") != parent
                        or not calls or set(calls.split(",")) != dependencies.get(path)
                        or (state == "Supported" and facts.get("CursorOwner49") != parent)):
                    raise ValueError(f"{name} {path} inconsistent startup proof")
            if "CursorGuard49" in facts and "CursorStartup49" not in facts:
                # The runtime checks the parent after an opaque call. Property
                # evidence remains useful but cannot prove the cursor survived.
                if state != "Partial" or facts["CursorGuard49"] != parent:
                    raise ValueError(f"{name} {path} inconsistent guarded cursor")
                gap = "Prove cursor survives external call"
            elif "GraphControl49" in facts:
                if state != "Supported" or "WindowEdge49" not in facts:
                    raise ValueError(f"{name} {path} inconsistent projected control")
                gap = "Verified projected route"
            elif "BuilderControl49" in facts:
                owner, native, codec, effects = facts["BuilderControl49"].split("\t")
                expected = "Partial" if "BranchOwner49" in facts else "Supported"
                if (state!=expected or owner!=parent or codec!="Raw48"
                        or [facts[k] for k in ("ProjectedChild48","SplitChild48") if k in facts]!=[parent] or not effects
                        or not native.startswith("c_triggerControlType")):
                    raise ValueError(f"{name} {path} inconsistent builder projection")
                if "BuilderEvent49" in facts and not {"ClickRoute48", "LocalClick49", "IndexedClick49", "ReverseClick49", "ExcludedClick49", "PredicateClick49"} & facts.keys():
                    raise ValueError(f"{name} {path} missing builder listener")
                gap = "Check sibling order" if expected=="Partial" else "Verified builder projection"
            elif "WindowEdge49" in facts:
                gap = "Prove property and event coverage"
            elif "CheckedRoute49" in facts:
                if state != "Supported" or facts.get("SplitChild48") != parent:
                    raise ValueError(f"{name} {path} inconsistent checkbox profile")
                gap = "Verified checkbox route"
            elif "Decoration49" in facts:
                owner, kind, effects = facts["Decoration49"].split("\t")
                animated = "AnimatedWriteout" in effects.split(",")
                expected = "Partial" if animated else "Supported"
                if (state != expected or facts.get("SplitChild48") != parent or owner != parent
                        or not effects or (animated and kind != "Label")):
                    raise ValueError(f"{name} {path} inconsistent decoration profile")
                gap = "Restore writeout character position" if animated else "Verified decoration route"
            elif "Displaced48" in facts:
                gap = "Prior instance and references"
            elif "SplitChild48" not in facts:
                gap = "Prove independent window reconstruction"
            elif "ClickRoute48" in facts or "ClickSelection48" in facts:
                gap = "Interactive property and event replay"
            else:
                gap = "Close property and alias use set"
            yield name, path, parent, state, gap, reason, *proof_columns(parent, facts)


def compare_cohort(before, after, reviewed=()):
    """Freeze the original unresolved set, including maps with no candidates."""
    baseline = list(inventory(before))
    current = {(row[0], row[1]):row for row in inventory(after)}
    old, _ = read_evidence(before)
    new, _ = read_evidence(after)
    if old.keys() != new.keys():
        raise ValueError("Changed map set")
    totals = {name:Counter() for name in old}
    # Require explicit review of newly extracted cells. Never count them
    # towards the original cohort or permit a removed field in exchange.
    additions = set()
    for name in old:
        prior, now = old[name][2].keys(), new[name][2].keys()
        if prior - now:
            raise ValueError(f"{name} changed field identities")
        for kind, path in now - prior:
            item = current.get((name, path))
            if kind != "Control" or not item or item[3:5] != ("Supported", "Verified projected route"):
                raise ValueError(f"{name} {path} unexpected new field")
            additions.add(f"{name}/{path}")
    if additions != set(reviewed):
        raise ValueError(f"Unmatched projected additions: {sorted(additions ^ set(reviewed))}")
    for row in baseline:
        name, path = row[:2]
        if row[3] != "Partial" or row[6] != "unresolved" or row[-1] != "single":
            continue
        target = current.get((name, path))
        if not target or target[2] != row[2]:
            raise ValueError(f"{name} {path} lost or changed owner")
        if target[3] == "Supported" and target[4] not in {"Verified projected route", "Verified builder projection"}:
            raise ValueError(f"{name} {path} needs review outside the graph")
        totals[name][target[3]] += 1
    return totals


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--baseline", type=Path, help="Track previously unresolved single-kind controls")
    parser.add_argument("--reviewed-addition", action="append", default=[], help="Exact map/field of a reviewed new projected control")
    args = parser.parse_args()
    if args.baseline:
        totals = compare_cohort(args.baseline, args.manifest, args.reviewed_addition)
        for name, result in sorted(totals.items()):
            print(name, dict(result))
        print("Original unresolved cohort", dict(sum(totals.values(), Counter())))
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
