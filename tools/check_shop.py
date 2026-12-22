"""Check the Station offline probe banks for same-match and fresh-match rollback."""
from argparse import ArgumentParser
import json
from pathlib import Path
from check_stages import samples


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify(first, fresh):
    """9 is an unmaterialized property, never accepted as a successful readback."""
    require(not first.samefile(fresh), "Two separate SC2 sessions are required")
    a, b = samples(first), samples(fresh)
    for name, run in (("original", a), ("restarted", b)):
        for phase, row in run.items():
            require(row["error"] == "", f"{name} {phase} {row['error']}")
            for seat in range(1, 4):
                require(row[f"cc{seat}"] == "1", f"{name} {phase} command center {seat}")
        require(float(run["Final"]["mission"]) > float(run["Restored"]["mission"]), name)
    require("Boot" in b and not any(k.startswith("Saved") for k in b), "Expected load-only run")
    require(a["Purchase11"]["allow"] != a["Saved"]["allow"], "Missing permission change")
    for i in range(12):
        row = a[f"Purchase{i}"]
        require(row[f"u{i}"] == "1" and row[f"b{i}"] == "0", f"Missing purchase {i}")
        previous = a["Saved" if i == 0 else f"Purchase{i-1}"]
        require(int(row["minerals"]) < int(previous["minerals"]), f"Missing debit {i}")
    require(a["Purchase11"]["ping"] == "0", "Marker not removed before rollback")
    require(a["Restored"]["ping"] != a["Saved"]["ping"], "No new marker after destruction")
    require(a["Saved"]["active"] == "1", "Expected one live continuation at capture")
    for run in (a, b):
        require(run["Final"]["active"] == "0", "Expected resumed action to finish")
    paired = {f"u{i}_1" for i in range(6)}
    for run in (a, b):
        for phase, row in run.items():
            for i in range(6):
                require(row[f"u{i}_1"] == row[f"u{i}"], f"{phase} missing paired armor {i}")
    require(paired.issubset(a["Saved3"]), "Missing armor probes")
    results = []
    for slot, mask, levels in [(1,"100100111111","000000000000"), (2,"010100111111","100000000000"),
                               (3,"000000000000","111111111111")]:
        suffix = "" if slot == 1 else str(slot)
        saved = a["Saved"+suffix]
        require(saved["slot"] == str(slot), f"Save slot {slot}")
        for name, run in (("original", a), ("restarted", b)):
            if slot == 3 and name == "original":
                continue
            row = run["Restored"+suffix]
            for prop in ("slot","mission","minerals","gas","allow"):
                require(row[prop] == saved[prop], f"{name} slot {slot} {prop}")
            for i in range(12):
                initial = saved[f"b{i}"]
                require(initial in ("9",mask[i]) and row[f"b{i}"] == mask[i],
                        f"{name} slot {slot} button {i}")
                require(row[f"u{i}"] == saved[f"u{i}"] == levels[i], f"{name} slot {slot} upgrade {i}")
            require(row["active"] == "1", f"{name} slot {slot} missing or duplicate continuation")
            if slot == 3:
                require(saved["ping"] == row["ping"] == "0", "Deleted marker returned")
                position = None
            else:
                position = [float(row[axis]) for axis in ("x", "y")]
                require(int(row["ping"]) > 0 and position == [24, 28], f"{name} slot {slot} marker")
            results.append(dict(session=name, slot=slot, enabled=mask, levels=levels,
                                position=position, active=int(row["active"]), armor=levels[:6],
                                finalActive=int(run["Final"]["active"]),
                                finalMission=float(run["Final"]["mission"]),
                                minerals=int(row["minerals"]), gas=int(row["gas"]),
                                mission=float(row["mission"]), permission=row["allow"]))
    for row in (a["BoughtAgain"], b["Final"]):
        require(row["u0"] == "1" and row["b0"] == "0" and row["b1"] == "1", "Repurchase")
    for row in (a["Next"], b["Next"]):
        require(row["u1"] == "1" and row["b1"] == "0" and row["b2"] == "1", "Next tier")
    return results


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("first", type=Path)
    cli.add_argument("fresh", type=Path)
    args = cli.parse_args()
    print(json.dumps(verify(args.first, args.fresh), indent=2))
