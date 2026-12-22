"""Validate staged SC2 probe observations against freshly isolated UMS banks."""
from argparse import ArgumentParser
import json
from pathlib import Path
import xml.etree.ElementTree as ET
from check_parts import inspect_parts


def samples(path):
    result = {}
    for section in ET.parse(path).findall("Section"):
        name = section.attrib["name"]
        if name in result:
            raise ValueError(f"Duplicate observation {name}")
        result[name] = {key.attrib["name"]: next(iter(key[0].attrib.values())) for key in section}
    return result


def verify(data, stage, snapshot):
    prefix = str(stage)
    observations = []
    for phase in ("Before", "Saved", "Changed", "Restored", "Later"):
        item = data.get(prefix + phase)
        if item is None:
            raise ValueError(f"Slot {stage} missing {phase} observation")
        if phase != "Before" and (item["error"] or int(item["slot"]) != stage):
            raise ValueError(f"Slot {stage} {phase}: {item['error'] or 'unexpected slot'}")
        observations.append(item)
    before, saved, changed, restored, later = observations
    clock = [float(item["mission"]) for item in (before, saved, changed, restored, later)]
    if not clock[0] == clock[1] == clock[3] == float(snapshot["mission"]):
        raise ValueError(f"Slot {stage} clock mismatch {clock}")
    for value in ("field", "minerals"):
        if before[value] != saved[value] or saved[value] != restored[value] or changed[value] == saved[value]:
            raise ValueError(f"Slot {stage} failed {value} rollback")
    extra = {}
    for prop in ("hero", "z", "m", "mask", "fog", "visible", "testMode"):
        if any(prop in row for row in observations):
            values = [row.get(prop) for row in observations]
            if None in values or not values[0] == values[1] == values[3]:
                raise ValueError(f"Slot {stage} {prop} mismatch {values}")
            if prop in ("hero", "z", "m") and values[2] == values[1]:
                raise ValueError(f"Slot {stage} unchanged selection probe {prop}")
            extra[prop] = values
    if "checks" in saved or "checks" in restored:
        for phase, row in (("save", saved), ("load", restored)):
            if int(row["checks"]) < 2 or int(row["miss"]) or int(row["drift"]):
                raise ValueError(f"Slot {stage} {phase} camera checks failed: {row}")
            extra[phase + "_lock_samples"] = int(row["checks"])
    if "scroll" in saved:
        extra["scroll"] = [int(row["scroll"]) for row in observations]
        extra["crawl"] = [float(row["crawl"]) for row in observations]
        if float(saved["crawl"]) > 0 and saved["crawl"] != restored["crawl"]:
            raise ValueError(f"Slot {stage} lost text crawl duration")
    return dict(stage=stage, clock=clock, observations=extra, field=int(saved["field"]), changed=int(changed["field"]),
                minerals=int(saved["minerals"]), save_seconds=float(saved["elapsed"]),
                load_seconds=float(restored["elapsed"]), files=len(snapshot["parts"]),
                keys=snapshot["total"], objects=int(snapshot["objects"]),
                advanced=clock[4] > clock[3] and clock[2] > clock[1])


def inspect_run(path, prefix):
    data = samples(path)
    if "Final" not in data:
        raise ValueError("Missing completion marker")
    results = []
    for stage in (1, 2, 3):
        for phase in ("Saved", "Restored"):
            error = data.get(str(stage) + phase, {}).get("error")
            if error:
                raise ValueError(f"Slot {stage} {phase}: {error}")
        candidates = []
        for side in "AB":
            path = prefix.with_name(prefix.name + side + ".SC2Bank")
            if not path.exists():
                continue
            try:
                entry = inspect_parts(path, stage)
            except StopIteration:
                continue
            if entry["title"] == f"Run {stage}":
                candidates.append(entry)
        if not candidates:
            raise ValueError(f"No probe snapshot for slot {stage}")
        snapshot = max(candidates, key=lambda x: x["revision"])
        results.append(verify(data, stage, snapshot))
    return results


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("evidence", type=Path)
    cli.add_argument("bank_prefix", type=Path)
    args = cli.parse_args()
    results = inspect_run(args.evidence, args.bank_prefix)
    print(json.dumps(results, indent=2))
    if not all(row["advanced"] for row in results):
        raise SystemExit("Paused or stalled mission clock, continuation requires separate evidence")
