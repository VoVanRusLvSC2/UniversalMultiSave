"""Read-only comparison with local editor research exports. No exports are bundled."""
import argparse
import csv
import json
from pathlib import Path


def records(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.DictReader(stream))


def compare(root):
    data = Path(__file__).resolve().parents[1] / "src/ums_scenario/catalog/signatures.json"
    catalog = json.loads(data.read_text(encoding="utf8"))
    registrations = records(root / "Reports/P994-P1005/GALAXY_SIGNATURES.csv")
    expected = {key for key, row in catalog.items() if row.get("editor97563")}
    if len(registrations) != len(expected) or {r["name"] for r in registrations} != expected:
        raise ValueError("Missing or repeated editor registrations")
    for row in registrations:
        signature = [row["result"], *(row["params"].split(",") if row["params"] else [])]
        if signature != catalog[row["name"]]["editor97563"] or len(signature)-1 != int(row["count"]):
            raise ValueError("Editor signature mismatch for " + row["name"])
    builds = {}
    for build, column in (("97563", "rva"), ("98745", "paired")):
        cases = records(root / build / "Recovery/galaxy_cases.csv")
        for idx, (case,row) in enumerate(zip(cases, registrations, strict=True)):
            if (int(case["index"]) != idx or int(row["index"]) != idx or
                    int(row[column],16) != int(case["registration_rva"],16)):
                raise ValueError(f"{build} registration identity mismatch at {idx}")
        builds[build] = len(cases)
    return dict(editorSignatures=len(expected),registrationMatches=builds,
                sdkDifferences=sorted(key for key in expected if catalog[key].get("sdk")
                                      and catalog[key]["sdk"] != catalog[key]["editor97563"]))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("export_root", type=Path)
    print(json.dumps(compare(cli.parse_args().export_root), indent=2))
