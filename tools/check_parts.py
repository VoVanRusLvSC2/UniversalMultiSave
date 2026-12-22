"""Inspect a UMS disk snapshot without writing player banks or starting SC2."""
from argparse import ArgumentParser
from pathlib import Path
import xml.etree.ElementTree as ET
import json


def inspect_parts(root: Path, stage: int) -> dict:
    sections = ET.parse(root).findall("Section")
    selected = next(s for s in sections if s.find(f"Key[@name='stage']/Value[@string='{stage}']") is not None)
    section = selected.attrib["name"]
    data = {k.attrib["name"]: k.find("Value").get("string") for k in selected}
    n = int(data.get("Parts", "0"))
    if not 0 <= n <= 31 or int(data["Ready"]) != len(selected) or "Check" not in data:
        raise ValueError("Invalid manifest or commit marker")
    seen = set()
    parts = []
    for i in range(n + 1):
        path = root if not i else root.with_stem(root.stem + str(i))
        doc = ET.parse(path)
        keys = doc.findall(f"Section[@name='{section}']/Key")
        names = {k.attrib["name"] for k in keys}
        if not keys or len(keys) != len(names) or seen.intersection(names):
            raise ValueError(f"Empty part or duplicate key in {path.name}")
        if any(s.get("name") in {"UMS11_Staging", "UMS12_Staging", "UMS12_Recovery"}
               for s in doc.findall("Section")):
            raise ValueError("Temporary recovery section was flushed")
        seen.update(names)
        parts.append(dict(file=path.name, keys=len(keys), bytes=path.stat().st_size))
    return dict(stage=stage, revision=int(data.get("rev", "0")), title=data.get("title"), mission=data.get("clock", data["time"]), objects=data["count"], total=len(seen),
                parts=parts, check_on_disk=data["Check"])


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("bank", type=Path)
    cli.add_argument("--stage", type=int, default=1)
    args = cli.parse_args()
    print(json.dumps(inspect_parts(args.bank, args.stage), indent=2))
