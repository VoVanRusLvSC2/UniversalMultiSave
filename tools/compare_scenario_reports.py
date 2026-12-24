"""Compare signed-off report sets without treating missing fields as fixes."""

import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path

STATES = {"Supported", "Partial", "Blocked", "Unsupported", "Unstable"}


def read_manifest(path):
    """Use a stable map key, independent of the output filename and build."""
    result = {}
    with path.open(encoding="utf-8-sig", newline="") as stream:
        for record in csv.DictReader(stream):
            name = record["map"].strip()
            if not name or name in result:
                raise ValueError(f"{path}: missing or repeated map {name!r}")
            report = path.parent / record["report"]
            contents = report.read_bytes()
            digest = hashlib.sha256(contents).hexdigest()
            if digest != record["sha256"].lower():
                raise ValueError(f"{name}: report digest mismatch")
            fields = {}
            for line, text in enumerate(contents.decode("utf-8-sig").splitlines(), 1):
                state, *values = text.split("\t", 3)
                if state not in STATES:
                    continue
                if len(values) < 2 or not all(values[:2]):
                    raise ValueError(f"{name}:{line}: incomplete field identity")
                key = tuple(values[:2])
                if key in fields:
                    raise ValueError(f"{name}:{line}: duplicate field {key}")
                fields[key] = (state, values[2] if len(values)>2 else "")
            if not fields or not record["revision"].strip():
                raise ValueError(f"{name}: missing inventory or revision")
            result[name] = (record["revision"], digest, fields)
    if not result:
        raise ValueError(f"{path}: empty map set")
    return result


def compare(before, after):
    """Preserve both explanations so changed claims remain reviewable."""
    if before.keys() != after.keys():
        raise ValueError(f"Different map sets: {sorted(before.keys() ^ after.keys())}")
    if len({item[0] for item in after.values()}) != 1:
        raise ValueError("Current reports must use one compiler revision")
    changes, maps = [], {}
    for name in sorted(before):
        old_rev, old_hash, old = before[name]
        revision, digest, new = after[name]
        counts = Counter(state for state, _ in new.values())
        partial = Counter(kind for (kind, _), (state, _) in new.items() if state=="Partial")
        for kind, field in sorted(old.keys() | new.keys()):
            prior, why = old.get((kind, field), ("Absent", ""))
            current, reason = new.get((kind, field), ("Absent", ""))
            if (prior, why) != (current, reason):
                changes.append(dict(map=name, kind=kind, field=field, before=prior,
                                    after=current, previous_reason=why, reason=reason))
        maps[name] = dict(previous_revision=old_rev, previous_sha256=old_hash,
                          revision=revision, sha256=digest, states=dict(counts),
                          partial_by_type=dict(partial), missing=len(old.keys()-new.keys()),
                          added=len(new.keys()-old.keys()))
    return dict(evidence="static compiler reports", maps=maps, changes=changes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("current", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    result = compare(read_manifest(args.baseline), read_manifest(args.current))
    args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False)+"\n", encoding="utf8")
    for name, row in result["maps"].items():
        print(name, row["states"], "missing", row["missing"], "added", row["added"])
    if any(row["missing"] or any(row["states"].get(s) for s in ("Blocked","Unsupported","Unstable"))
           for row in result["maps"].values()):
        raise SystemExit("Review missing or unsafe fields in the comparison")


if __name__ == "__main__":
    main()
