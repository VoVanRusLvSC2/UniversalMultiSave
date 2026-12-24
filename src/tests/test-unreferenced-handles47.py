"""A declaration-only handle must not hide an assignment through a record."""
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.analysis.records import unused_members
from ums_scenario.fields import generate

for kind in ("region","revealer","actor"):
    text=f"""
struct gs_Inner {{
    {kind}[2] lv_areas;
    int lv_total;
}};
struct gs_Outer {{
    gs_Inner[3] lv_inner;
}};
gs_Outer gv_root;
void InitMap() {{ gv_root.lv_inner[1].lv_total=7; }}
"""
    path="gv_root.lv_inner[i0].lv_areas[i1]"
    rows=[(path,kind,[("i0",3),("i1",2)])]
    assert unused_members(text,rows)=={path}
    for expr in ("Use(gv_root)", "Use(gv_root.lv_inner[2])",
                 "gv_root.lv_inner[0]=gv_root.lv_inner[1]",
                 "Use(gv_root.lv_inner[1].lv_areas[0])",
                 "gv_root.lv_inner[1].lv_areas[0]=null"):
        assert not unused_members(text+"void F(){ "+expr+"; }",rows)
    assert not unused_members(text+"void Broken( {",rows)
    state=ScriptState(rows=rows,roots={"gv_root"})
    owners={"gv_root.lv_inner[].lv_areas[]":"Vision registry"} if kind=="revealer" else {}
    if owners:
        _,unowned=generate(text,(),(),expanded=True,scripts=state)
        assert "Absent only" in unowned
    _,report=generate(text,(),(),expanded=True,scripts=state,owners=owners)
    assert f"Unused\t{kind}\t{path}" in report
print("PASS declaration-only region, revealer and actor fields in indexed script records, copies and escapes excluded")
