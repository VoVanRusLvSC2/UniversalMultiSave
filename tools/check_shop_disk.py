"""Compare the Station probe with an isolated pair of UMS12 banks, read-only."""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET

from check_parts import inspect_parts
from check_shop import require, verify


def snapshot(bank, stage):
    info = inspect_parts(bank, stage)
    name, = [s.get("name") for s in ET.parse(bank).findall("Section")
             if s.find(f"Key[@name='stage']/Value[@string='{stage}']") is not None]
    values = {}
    for part in info["parts"]:
        for s in ET.parse(bank.with_name(part["file"])).findall("Section"):
            if s.get("name") == name:
                values.update({k.get("name"): k.find("Value").get("string") for k in s})
    require(values.get("format") == "12", "Expected Bank 12")
    return values


def compare(script, observations, banks):
    # Derive the generated keys from this specific fixture, never from array order on disk.
    controls = {c: key for key, c in re.findall(
        r'k="(A\w+)";\s*if \(\w+>0\) \{ UMSX_Control\(k,(\w+),true', script)}
    actions = [fn for fn in script.split("\n}") if "TechTreeUpgradeAddLevel(6," in fn]
    buttons = [controls[re.search(r'UMSX_DialogControlSetEnabled\((\w+),', fn)[1]]
               for fn in actions]
    grants = [re.findall(r'TechTreeUpgradeAddLevel\(6, "([^"]+)", 1\)', fn) for fn in actions]
    require(len(set(buttons)) == len(actions) == 12, "Unexpected shop actions")
    require(list(map(len, grants)) == [2]*6 + [1]*6, "Unexpected paired grants")
    require(len({x for pair in grants for x in pair}) == 18, "Duplicate grant")
    result = []
    for row in observations:
        if row["session"] != "restarted":
            continue
        slot = row["slot"]
        bank, = [b for b in banks if ET.parse(b).find(
            f"Section/Key[@name='stage']/Value[@string='{slot}']") is not None]
        data = snapshot(bank, slot)
        for i, prop in enumerate(("minerals", "gas")):
            require(data[f"res1_{i}"] == str(row[prop]), f"Slot {slot} {prop}")
        for i, key in enumerate(buttons):
            flags = int(data[f"control_{key}_1"].split()[0])
            require(bool(flags & 4) == (row["enabled"][i] == "1"), f"Slot {slot} control {i}")
            for link in grants[i]:
                # The technology snapshot is sparse. Missing entries represent level zero.
                require(data.get("up6_" + link, "0") == row["levels"][i], f"Slot {slot} {link}")
        result.append(dict(slot=slot, records=len(data), buttons=len(buttons), upgrades=18,
                           minerals=row["minerals"], gas=row["gas"], enabled=row["enabled"]))
    require(sorted(r["slot"] for r in result) == [1, 2, 3], "Missing restarted slot")
    return result


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("script", type=Path, help="Prepared MapScript.galaxy before probe insertion")
    cli.add_argument("first", type=Path)
    cli.add_argument("fresh", type=Path)
    cli.add_argument("banks", nargs=2, type=Path)
    args = cli.parse_args()
    print(json.dumps(compare(args.script.read_text("utf-8-sig"),
                             verify(args.first, args.fresh), args.banks), indent=2))
