"""Reproduce the NativeLib control-borrow catalog from TriggerLib XML."""
import argparse
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1] / "src"
sys.path.insert(0,str(ROOT))


def catalog(root):
    records = {}
    for entry in root.iter("Element"):
        key = (entry.get("Type"), entry.get("Id"))
        if key in records:
            raise ValueError(f"Duplicated library element {key}")
        records[key] = entry

    def lookup(ref):
        if ref is None or ref.get("Library")!="Ntve":
            return None
        return records.get((ref.get("Type"),ref.get("Id")))

    def one(node, label):
        if node is None:
            return None
        children = node.findall(label)
        return lookup(children[0]) if len(children)==1 else None

    result = {}
    for (kind,_), entry in records.items():
        if kind!="FunctionDef" or entry.find("FlagCall") is None:
            continue
        if any(c.tag not in {"Identifier","Label","FlagCall","ReturnType","Parameter","FunctionCall"} for c in entry):
            continue
        args = [lookup(item) for item in entry.findall("Parameter")]
        if len(args)!=2 or any(arg is None for arg in args):
            continue
        types = [arg.find("ParameterType/Type") for arg in args]
        if [t.get("Value") if t is not None else "" for t in types]!=["control","int"]:
            continue
        ret=one(entry,"FunctionCall")
        invoke=one(ret,"FunctionDef")
        if invoke is None or invoke.findtext("Identifier")!="Return":
            continue
        expr=one(one(ret,"Parameter"),"FunctionCall")
        native=one(expr,"FunctionDef")
        if native is None or native.find("FlagNative") is None:
            continue
        name=native.findtext("Identifier","")
        if not name.startswith("DialogControlGetPropertyAs"):
            continue
        values=[lookup(value) for value in expr.findall("Parameter")]
        if len(values)!=3 or any(v is None or len(v)!=2 for v in values):
            continue
        if one(values[0],"Parameter") is not args[0] or one(values[2],"Parameter") is not args[1]:
            continue
        preset=one(values[1],"Preset")
        if preset is None or not preset.findtext("Value","").startswith("c_triggerControlProperty"):
            continue
        helper="libNtve_gf_"+entry.findtext("Identifier","")
        if helper in result:
            raise ValueError(f"Ambiguous control getter {helper}")
        result[helper] = (name, preset.findtext("Value"))
    return result


def render(entries):
    lines=['"""Generated from NativeLib with tools/check_control_reads.py. Only borrowed handles."""',
           '', 'CONTROL_READS = {']
    lines.extend(f'    "{name}": ("{api}", "{prop}"),' for name,(api,prop) in sorted(entries.items()))
    return "\n".join([*lines,"}",""])


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("library",type=Path)
    parser.add_argument("--write",action="store_true")
    args=parser.parse_args()
    output=ROOT/"ums_scenario/catalog/control_reads.py"
    entries=catalog(ET.parse(args.library).getroot())
    if not entries:
        raise ValueError("No direct getters found in NativeLib")
    if args.write:
        output.write_text(render(entries),encoding="utf-8",newline="\n")
    if output.read_text("utf-8")!=render(entries):
        raise ValueError("NativeLib control getter catalog changed")
    print(f"PASS {len(entries)} direct control getters match NativeLib")
