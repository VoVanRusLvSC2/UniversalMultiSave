"""Inventory editor value types and their observed native ABI without guessing from names."""
from argparse import ArgumentParser
import json
from pathlib import Path
import xml.etree.ElementTree as ET


def gui_types(native_library, catalog):
    root = ET.parse(native_library)
    result = {e.get("Value"): set() for e in root.findall(".//Type") if e.get("Value")}
    params = {e.get("Id"): e.find("ParameterType/Type")
              for e in root.findall(".//Element[@Type='ParamDef']")}
    for node in root.findall(".//Element[@Type='FunctionDef']"):
        if node.find("FlagNative") is None:
            continue
        row = catalog.get(node.findtext("Identifier"), {})
        signature = row.get("editor97563")
        if not signature or signature != row.get("sdk"):
            continue
        fields = [node.find("ReturnType/Type")]
        fields += [params.get(p.get("Id")) for p in node.findall("Parameter")]
        if len(signature) != len(fields):
            continue
        for field, kind in zip(fields, signature):
            if field is not None and field.get("Value") in result and kind != "void":
                result[field.get("Value")].add(kind)
    return {name:sorted(values) for name,values in sorted(result.items())}


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("native_library", type=Path)
    args = cli.parse_args()
    folder = Path(__file__).resolve().parents[1] / "src/ums_scenario/catalog"
    catalog = json.loads((folder/"signatures.json").read_text(encoding="utf-8"))
    print(json.dumps(gui_types(args.native_library, catalog), indent=2))
