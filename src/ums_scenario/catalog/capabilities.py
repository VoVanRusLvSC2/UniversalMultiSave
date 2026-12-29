"""Evidence ledger. A known signature or adapter does not prove a round trip."""
from pathlib import Path
import json
from ..native import core
from ..analysis.call_graph import functions

DATA = Path(__file__).with_name("signatures.json")
effect = core.action_effect


def generate(editor, sdk, triggerlib=None):
    from audit_actions import signatures
    catalog = {}
    for version, path in [("editor97563",editor), *[("sdk",p) for p in sdk]]:
        for name, signature in signatures(path.read_text("utf-8-sig")).items():
            entry = catalog.setdefault(name, {})
            entry[version] = signature
            entry.setdefault("sources", []).append(path.name)
    if triggerlib:
        import xml.etree.ElementTree as ET
        tree = ET.parse(triggerlib)
        for node in tree.findall(".//Element[@Type='FunctionDef']"):
            name = node.findtext("Identifier")
            if name not in catalog or node.find("FlagNative") is None:
                continue
            entry = catalog[name]
            entry["guiId"] = node.get("Id")
            entry["guiFlags"] = sorted(child.tag[4:] for child in node if child.tag.startswith("Flag"))
            entry["sources"].append(triggerlib.name)
    DATA.write_text(json.dumps(catalog, sort_keys=True, indent=1), encoding="utf-8")


def audit(sources):
    files = [
        (path, code, [(f.name, f.body_start, f.body_end, f.calls, bool(f.waits))
                      for f in functions(code)])
        for path, code in sources.items()
    ]
    return json.loads(core.action_ledger(
        DATA.read_text("utf-8"), DATA.with_name("sdk_types.json").read_text("utf-8"), files))


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description="Rebuild the Galaxy declaration ledger")
    parser.add_argument("--editor97563",type=Path,required=True)
    parser.add_argument("--triggerlib",type=Path,required=True)
    parser.add_argument("sdk",type=Path,nargs="+")
    args = parser.parse_args()
    generate(args.editor97563,args.sdk,args.triggerlib)
