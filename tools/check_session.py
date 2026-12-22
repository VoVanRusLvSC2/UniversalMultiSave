"""Compare an earlier SC2 probe save to a load-only run after restarting SC2."""
from argparse import ArgumentParser
import json
from pathlib import Path

from check_stages import samples


def compare(original, restarted, slot=1):
    if original.samefile(restarted):
        raise ValueError("Provide separate evidence files")
    saved = samples(original)[f"{slot}Saved"]
    data = samples(restarted)
    if saved["error"] or int(saved["slot"]) != slot:
        raise ValueError("Invalid source save")
    if "Boot" not in data or "Final" not in data or any(k.endswith("Saved") for k in data):
        raise ValueError("Expected a complete load-only probe")
    runs = []
    for key in sorted(k for k in data if k.endswith("Changed")):
        prefix = key[:-len("Changed")]
        changed, restored, later = (data[prefix + phase] for phase in ("Changed", "Restored", "Later"))
        for row in (restored, later):
            if row["error"] or int(row["slot"]) != slot:
                raise ValueError(f"{prefix} load failed or wrong slot: {row}")
        for prop in ("field", "minerals", "mission"):
            if float(restored[prop]) != float(saved[prop]):
                raise ValueError(f"{prefix} {prop} differs from earlier save")
        if changed["minerals"] == saved["minerals"] or float(changed["mission"]) == float(saved["mission"]):
            raise ValueError(f"{prefix} expected a different balance and time before loading")
        if float(later["mission"]) <= float(restored["mission"]):
            raise ValueError(f"{prefix} clock stalled")
        runs.append({k: [r[k] for r in (changed, restored, later)] for k in ("mission", "minerals", "field")})
    if not runs or sum(k.endswith("Restored") for k in data) != len(runs):
        raise ValueError("Incomplete load observations")
    return runs


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("original", type=Path)
    cli.add_argument("restarted", type=Path)
    cli.add_argument("--slot", type=int, default=1)
    args = cli.parse_args()
    print(json.dumps(compare(args.original, args.restarted, args.slot)))
