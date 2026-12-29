"""Evidence must follow constructor sites without hiding ambiguous array writers."""
import csv
import hashlib
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from partial_audit import audit
from ums_scenario.analysis.object_registry import ObjectRegistry, describe_partial

facts = {
    "widgetOwners": [["buttons[]","Control","panel"],["buttons[]","Control","panel"]],
    "rawControls": [[0,"Button",["1"],25]],
    "controlEffects": [["buttons[]",[],[],[],["Borrow"],[]],["buttons[]",[],[],[],[],[]]],
}
registry = ObjectRegistry(facts)
assert registry.describe("Control","buttons[i0]")["stage"]=="untyped-site"
assert "buttons[]" not in registry.effects
facts["rawControls"].append([1,"Label",["2"],50])
assert ObjectRegistry(facts).controls["buttons[]"].allocation_gap()=="mixed-types"

source = """
int gv_panel;
int gv_button;
void Setup() {
    DialogCreate(10,10,c_anchorCenter,0,0,true);
    gv_panel=DialogLastCreated();
    DialogControlCreate(gv_panel,c_triggerControlTypeButton);
    gv_button=DialogControlLastCreated();
}
"""
rows = ["Partial\tControl\tgv_button\tExisting control","Partial\tDialog\tgv_panel\tExisting window"]
describe_partial(source,rows)
assert len(rows)==4
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    report = root/"report.tsv"
    report.write_text("\n".join(rows),"utf8")
    manifest = root/"batch.csv"
    with manifest.open("w",encoding="utf8",newline="") as stream:
        writer=csv.writer(stream)
        writer.writerow(["map","revision","report","sha256"])
        writer.writerow(["example","1",report.name,hashlib.sha256(report.read_bytes()).hexdigest()])
    audit(manifest,root/"gap")
    data=json.loads((root/"gap.json").read_text("utf8"))
    assert data["counts"]=={"example":{"Partial":2}}
    assert sum(r["total"] for r in data["object_evidence"])==2
print("PASS ambiguous writers, conflicting effects and digest-bound object evidence")

from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.object_registry import remember_private
from ums_scenario.frontend.recovery_ast import index
from unittest.mock import patch
facts=index(source)["widgets"]
state=ScriptState(private_include_names={"gv_button"})
remember_private(state,"lib.galaxy",facts)
assert set(state.source_evidence)=={("Control","gv_button")}
private=rows[:1]
with patch("ums_scenario.frontend.recovery_ast.index", side_effect=AssertionError("unnecessary reindex")):
    describe_partial("rewritten", private, state.source_evidence)
detail=json.loads(private[-1].split("\t",3)[3])
assert detail["origins"] and detail["source"]=="lib.galaxy"
assert private[0].startswith("Partial")
print("PASS source-level private claims survive rewriting without a second index or status change")

def anchor_types(owner="panel", borrowed=True, aliases=(), supported=("caption",)):
    data = {
        "widgetOwners": [["action","Control","panel"],["caption","Control",owner]],
        "rawControls": [[1,"Label",None,70]],
        "linkedControls": [[0,"Button",None,[[1],aliases]]],
        "relativeControls": [[1,"action"]] if borrowed else [],
    }
    registry = ObjectRegistry(data)
    return dict(registry.anchor_types(data, {"action":"panel","caption":owner},
                                      {"action":"Button","caption":"Label"},supported))

assert anchor_types()=={"action":{"Button"}}
assert not anchor_types(owner="other")
assert not anchor_types(borrowed=False)
assert not anchor_types(aliases=["selected"])
assert not anchor_types(supported=())
print("PASS projected hosts require every sibling codec and exact anchor provenance")


# A summary may have the expected *number* of type claims and still
# omit a site if two cursor routes describe the same publication.
from copy import deepcopy
from ums_scenario.analysis.registered_effects import isolated_effects

button = "c_triggerControlTypeButton"
one = "libNtve_gf_CreateDialogItemButton"
multi = {
    "widgetOwners": [["buttons[]","Control","panel"],["buttons[]","Control","panel"]],
    "rawControls": [[0,button,[],5]],
    "dispatchControls": [[[0,button,[],5],["Setup"]]],
    "controlEffects": [["buttons[]",[one],[],[],[],[]]],
}
prior = deepcopy(multi)
assert not isolated_effects(multi, [])
assert multi==prior
multi["dispatchControls"][0][0][0] = 1
assert "buttons[]" in isolated_effects(multi, [])
assert not isolated_effects(multi, ["Setup"])
assert ObjectRegistry(multi).controls["buttons[]"].allocation_gap()=="untyped-site"
assert ObjectRegistry.registered(multi, "").describe("Control","buttons[i0]")["stage"]=="typed"
# Text and exact symbol sets are both valid external scopes. A substring
# match inside another symbol must not stop a symbol-based lookup.
for outside in ("Setup", {"Setup"}):
    assert ObjectRegistry.registered(multi, outside).describe("Control","buttons[i0]")["stage"]=="untyped-site"
assert ObjectRegistry.registered(multi, {"SetupOther"}).describe("Control","buttons[i0]")["stage"]=="typed"
# The cursor alone may not reveal the parent. A registered factory
# must prove that owner before this type evidence can become a profile.
from types import SimpleNamespace
from ums_scenario.analysis.registered_effects import registered_profiles
from ums_scenario.analysis.control_plan import covered_operations
multi["widgetOwners"][0][2]="?"
multi["widgetOwners"][1][2]="?"
registry=ObjectRegistry.registered(multi, "")
assert registry.controls["buttons[]"].allocation_gap()=="unresolved-owner"
assert not registry.controls["buttons[]"].type_gap()
effects=isolated_effects(multi, [])
assert "buttons[]" in effects
state=SimpleNamespace(registered_effects=effects)
field="buttons[i0]"
params=([(field,"Control",())],state)
assert not registered_profiles(*params,{}, {},{field},covered_operations)
assert not registered_profiles(*params,{field:("panel",)}, {},{field},covered_operations)
assert registered_profiles(*params,{field:("panel",),"panel":("",)}, {},{field},covered_operations)
multi["controlEffects"] *= 2
assert not isolated_effects(multi, [])
print("PASS registered coverage is per site, excludes duplicate effects and leaves cached facts unchanged")

# A getter after Wait belongs to the source even without a constructor claim.
# Character offsets refer to the Python string including non-BMP comments.
pending = source.replace("gv_button=Dialog", "// 🛰\n    Wait(0.0,c_timeGame);\n    gv_button=Dialog")
facts=index(pending)["widgets"]
unresolved=ObjectRegistry(facts)
assert "gv_button" not in unresolved.controls
state=ScriptState(private_include_names={"gv_button"})
remember_private(state,"lib.galaxy",facts,unresolved,pending)
assert "gv_button" not in unresolved.controls
before=state.source_evidence["Control","gv_button"]
assert before["stage"]=="no-publication"
offset=pending.index("DialogControlLastCreated")
assert before["unclaimed_reads"]==[dict(offset=offset,previous="Wait",
                                       before_wait="DialogControlCreate",line=1+pending[:offset].count("\n"))]
trace=["Partial\tControl\tgv_button\tExisting control"]
describe_partial(pending,trace)
assert json.loads(trace[1].split("\t",3)[3])["unclaimed_reads"]==before["unclaimed_reads"]
print("PASS unresolved reads retain original offsets and never grant an owner")

# A row may create the same child variable in two separate steps. Neither
# duplicate registrations nor an anonymous child may silently pass ownership.
row = {
    "widgetOwners": [("panel", "Dialog", "#9"), ("label", "Control", "panel"),
                     ("label", "Control", "#9")],
    "registrations": [("panel", "Dialog", 12), ("label", "Control", 13),
                      ("label", "Control", 15)],
    "unboundChildren": [("#9", "Make", 16, "Setup")],
}
family = ObjectRegistry(row)
assert family.private_family("panel", ["label"], [16], publications={"label": 2})
assert not family.private_family("panel", ["label"], publications={"label": 2})
row["registrations"][2] = row["registrations"][1]
assert not ObjectRegistry(row).private_family("panel", ["label"], [16], publications={"label": 2})
assert family.private_family("panel", ["label"], [16], publications={"label": 2})
print("PASS atomic ownership keeps immutable, distinct registrations and anonymous sites")


# Two concrete cells of a shared declaration can have different parents.
# Insertion order must never choose which of them certifies the anchor.
data = {
    "widgetOwners": [["a[]","Control","panel[]"], ["c[]","Control","panel[]"]],
    "rawControls": [[1,"Label",None,70]],
    "linkedControls": [[0,"Button",None,[[1],[]]]],
    "relativeControls": [[1,"a[]"]],
}
registry = ObjectRegistry(data)
cells = {"a[1]":"panel[1]", "c[1]":"panel[1]"}
raw = {"a[1]":"Button", "c[1]":"Label", "c[0]":"Label"}
assert dict(registry.anchor_types(data, cells, raw, set(raw))) == {"a[]":{"Button"}}
for projected in ({"c[0]":"panel[0]", **cells}, {**cells, "c[0]":"panel[0]"}):
    assert not dict(registry.anchor_types(data, projected, raw, set(raw)))
print("PASS an expanded sibling cannot certify a different anchor by insertion order")

from ums_scenario.analysis.registered_effects import isolated_windows

window = ["record.panel", 1, ["DialogSetVisible"], [], []]
facts = {"windowEffects":[window], "registrations":[["record.panel", "Dialog", 32]]}
assert isolated_windows(facts, []) == {"record.panel":"DialogSetVisible"}
assert not isolated_windows(dict(facts, invalidWrites=["record"]), [])
assert not isolated_windows(dict(facts, windowEffects=[window, window]), [])
assert not isolated_windows(dict(facts, directWidgets=facts["registrations"]), [])
print("PASS duplicate origins, conflicting summaries and record writes reject window evidence")
