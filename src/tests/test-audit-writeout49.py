"""An animated label cannot pass the typed audit as a static decoration."""
import sys
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
import audit_typed_controls as audit


def inspect(state, effects, owner="panel", kind="Label", cursor=None):
    fields = {("Control", "label"): (state, "fixture")}
    evidence = {("Decoration49", "Control", "label", f"{owner}\t{kind}\t{effects}"): 1}
    for key in ("LiveControl48", "LiveOwnerCheck", "StockPosition", "SplitChild48"):
        evidence[key, "Control", "label", "panel"] = 1
    for key, value in (cursor or {}).items():
        evidence[key, "Control", "label", value] = 1
    with patch.object(audit, "read_evidence", return_value=({"test": (None, None, fields)}, {"test": evidence})):
        return list(audit.inventory(None))[0][4]


assert inspect("Partial", "AnimatedWriteout,Position") == "Restore writeout character position"
assert inspect("Supported", "Position") == "Verified decoration route"
for case in (("Supported", "AnimatedWriteout"), ("Partial", "Position"),
             ("Partial", "AnimatedWriteout", "other"), ("Partial", "AnimatedWriteout", "panel", "Image")):
    try:
        inspect(*case)
    except ValueError:
        continue
    raise AssertionError(case)
print("PASS decoration audit rejects missing or overstated writeout evidence")

proof = {"CursorGuard49": "panel", "CursorOwner49": "panel",
         "CursorStartup49": "panel\tHelper", "CursorDependency49": "Helper\tLibrary\t12"}
assert inspect("Supported", "Position", cursor=proof) == "Verified decoration route"
for missing in proof:
    try:
        inspect("Supported", "Position", cursor={k:v for k,v in proof.items() if k != missing})
    except ValueError:
        continue
    raise AssertionError(missing)
print("PASS startup audit requires parent, runtime check and external dependency")
