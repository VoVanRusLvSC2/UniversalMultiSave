"""A single projected field must never hide an unbound sibling in the report."""
from pathlib import Path
import runpy
import json

audit = runpy.run_path(str(Path(__file__).resolve().parents[2] / "tools/audit_data_classes.py"))
data = audit["summarize"]([
    ["Supported", "Control", "window.button"],
    ["Partial", "Dialog", "panel1", "Live only"],
    ["Partial", "Dialog", "panel2", "Live only"],
    ["ExternalUnboundMember", "int", "window.option", "Live owner"],
    ["ExternalSkipped", "Options", "window", "Unknown members"],
], {"library": {"state": {"globals": [["window", "Options", [], 1]]}}})
assert not data["globalsWithoutDirectReportRow"]
assert data["unboundExternalMembers"] == [{"member":"window.option","type":"int","reason":"Live owner"}]
assert data["limitations"]["Partial"] == [{"type":"Dialog","reason":"Live only","count":2}]
assert len(data["risks"]) == 2
json.dumps(data)
print("PASS projected fields do not hide unbound siblings or group away partial reasons")
