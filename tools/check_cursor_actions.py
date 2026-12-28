"""Audit imported UI-cursor contracts against editor TriggerLib exports."""
from argparse import ArgumentParser
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from ums_scenario.catalog.cursor_natives import _SWARM_ACTIONS

# NativeLib GUI control-flow primitives. Anything else must have a checked
# SDK declaration and appear in the runtime proof's dependency list.
PRIMITIVES = {"SetVariable", "IncrementInteger", "Comparison", "IfThenElse"}


def audit(swarm, native):
    nodes = {(lib, e.get("Type"), e.get("Id")): e
             for lib, path in (("Hots", swarm), ("Ntve", native))
             for e in ET.parse(path).iter("Element")}
    for name, (arity, calls) in _SWARM_ACTIONS.items():
        root, = [k for k, e in nodes.items() if k[:2] == ("Hots", "FunctionDef")
                 and e.findtext("Identifier") == name]
        action = nodes[root]
        if len(action.findall("Parameter")) != arity or action.find("FlagAction") is None:
            raise ValueError(f"Changed signature for {name}")
        todo = [root]
        seen = set()
        found = set()
        while todo:
            key = todo.pop()
            if key in seen:
                continue
            seen.add(key)
            node = nodes[key]
            if key[1] == "FunctionDef" and key != root:
                if key[0] != "Ntve":
                    raise ValueError(f"Unreviewed action {key}")
                found.add(node.findtext("Identifier"))
                continue
            for child in node.iter():
                if child.tag in {"ScriptCode", "CustomScript", "Script"}:
                    raise ValueError(f"Embedded script in {key}")
                kind = child.get("Type")
                if child.get("Library") and kind not in {"Label", "Preset", "PresetValue", "Category"}:
                    todo.append((child.get("Library"), kind, child.get("Id")))
        if found - PRIMITIVES != set(calls.split()):
            raise ValueError(f"Changed call closure for {name}: {sorted(found)}")
        if ("SoundWait" in found) != (action.find("FlagCreateThread") is not None):
            raise ValueError(f"Changed suspension boundary for {name}")
        print(name, arity, sorted(found))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("swarm", type=Path)
    parser.add_argument("native", type=Path)
    args = parser.parse_args()
    audit(args.swarm, args.native)
