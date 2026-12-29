"""Keep declared constructors apart from proof of full property support."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from ui_batches import investigation_keys
from ums_scenario.analysis.object_registry import ObjectRegistry
from ums_scenario.frontend.recovery_ast import index


def describe(kind, offset=0):
    source = "\n" * offset + """
int gv_frame;
int gv_window;
void Make(int parent, int kind) { DialogControlCreate(parent, kind); }
void Outer(int kind, int owner) { Make(owner, kind); }
void Bind() {
    Outer(c_triggerControlTypeKIND, gv_window);
    gv_frame = DialogControlLastCreated();
}
""".replace("KIND", kind)
    ast = index(source)
    assert not ast["errors"]
    facts = ast["widgets"]
    result = ObjectRegistry.registered(facts, "").describe("Control", "gv_frame")
    assert result["kinds"] == [] and result["stage"] == "untyped-site", result
    row, = result["factory_origins"]
    assert row["declared"] == "c_triggerControlType" + kind
    assert row["factory"] == "Outer" and not row["inferred"]
    assert row["line"] == offset + 7 and row["publication"] == offset + 8, row
    return result


items = [dict(map=name, field="gv_frame", stage="untyped-site", evidence=describe(kind, i))
         for i, (name, kind) in enumerate([("A", "Portrait"), ("B", "Portrait"), ("C", "Slider")])]
groups = list(investigation_keys([dict(kind="Control", items=items)]))
assert len(groups) == 2 and sorted(g["fields"] for g in groups) == [1, 2]
assert all(g["basis"] == "constructor" for g in groups)
print("PASS custom constructors grouped by declared class with per-site lines, no promotion")

for kind in ("Label", "Image", "ListBox"):
    source = f"""
int gv_host;
int gv_cell;
void Create() {{
    DialogControlCreateInPanel(gv_host, c_triggerControlType{kind});
    gv_cell = DialogControlLastCreated();
}}
"""
    facts = index(source)["widgets"]
    result = ObjectRegistry.registered(facts, "").describe("Control", "gv_cell")
    assert result["origins"] == ["gv_host"], result
    if kind == "ListBox":
        origin, = result["factory_origins"]
        assert origin["declared"] == "c_triggerControlTypeListBox" and not origin["inferred"]
    else:
        assert result["kinds"] == ["c_triggerControlType" + kind]
    dynamic = source.replace("c_triggerControlType" + kind, "Kind()")
    untyped = ObjectRegistry.registered(index(dynamic)["widgets"], "").describe("Control", "gv_cell")
    assert not untyped["kinds"]
print("PASS panel child typing retains the owner and excludes dynamic classes")
