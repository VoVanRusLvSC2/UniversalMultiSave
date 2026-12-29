"""An event token, its grid and the durable selection must agree."""
from ums_scenario.analysis.ui_graph import UIGraph
from ums_scenario.compiler.selections import Selection, certify_selections
from ums_scenario.native import core
from ums_scenario.verification.graph_controls import built_controls

source = """
int gv_win;
int[5][4] gv_grid;
int[8] gv_active;
void Build(int i,int j){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_win=DialogLastCreated();
    libNtve_gf_CreateDialogItemButton(gv_win,70,70,c_anchorTopLeft,0,0,StringToText(""),StringToText(""),"");
    gv_grid[i][j]=DialogControlLastCreated();
}
bool Click(bool test,bool run){
    int selected;
    int i;
    selected=c_invalidDialogControlId;
    if (test && EventDialogControl()==gv_grid[1][1]) {return false;}
    selected=EventDialogControl();
    libNtve_gf_SetDialogItemColor(selected,Color(15,100,30),PlayerGroupSingle(EventPlayer()));
    for(i=0;i<5;i+=1){
        if(selected==gv_grid[i][1]){gv_active[EventPlayer()]=gv_grid[i][1];}
    }
    return true;
}
"""
grid, selection = "gv_grid[i0][i1]", "gv_active[i0]"
route = f"IndexedClick49\tControl\t{grid}\tgt_Click\tClick\tgv_grid[1][1]\t1"


def check(src, event=route):
    graph = UIGraph()
    graph.selection_sources[selection]=grid
    raw = {grid:"c_triggerControlTypeButton"}
    report = [f"SplitChild48\tControl\t{grid}\tgv_win", event,
              f"Partial\tControl\t{grid}\tRecreate button"]
    rows = [(grid,"Control",[("i0",5),("i1",4)])]
    built_controls(src,report,graph,raw,{},set(),rows=rows)
    return "\n".join(report)


# The first row belongs to another family. Filtering it must not shift
# the indices used to look up constructor, writes or event evidence.
facts = {
    "widgetOwners": [("other",), ("gv_grid[][]",)],
    "selectionEffects": [
        (["otherAlias"], ("other", ["DialogControlCreate"], [], [], [], [])),
        (["gv_active[]"], ("gv_grid[][]", ["libNtve_gf_CreateDialogItemButton"],
                            ["DialogControlSetVisible"], ["Click"], [], [])),
    ],
}
aliases = {selection: grid}
assert core.selection_bindings(facts, aliases, set()) == {"gv_grid[][]": ([selection], 1)}
assert not core.selection_bindings(facts, aliases, {"gv_active"})
facts["widgetOwners"].append(("gv_active[]",))
assert not core.selection_bindings(facts, aliases, set())

report=check(source)
assert "libNtve_gf_SetDialogItemColor" in report, report
assert f"SelectionUse50\tControl\t{selection}\t{grid}\tgv_win" in report
assert "SelectionUse50" not in check(source,"")
assert "SelectionUse50" not in check(source.replace("    libNtve_gf_SetDialogItemColor",
                                                   "    Wait(1.0,c_timeGame); libNtve_gf_SetDialogItemColor"))
for edit in ("Other(selected);", "selected=0;", "gv_win=selected;", "DialogControlDestroy(selected);"):
    assert "SelectionUse50" not in check(source.replace("    for(", "    "+edit+" for(")), edit
print("PASS grid click color, selection references and unknown local uses")


def late_failure():
    # The second alias has no plan. It must not publish the first one's
    # status or a verification helper before the entire group is accepted.
    plans = {"current": Selection("buttons[i0]", (("i0", 3),), "host", "c_triggerControlTypeButton")}
    rows = [("current", "Control", []), ("other", "Control", [])]
    report = [
        "Partial\tControl\tcurrent\tSelected button",
        "Partial\tControl\tother\tSelected button",
        "SelectionUse50\tControl\tcurrent\tbuttons[i0]\thost",
        "SelectionUse50\tControl\tother\tbuttons[i0]\thost",
    ]
    original = list(report)
    helpers, guards = [], []
    try:
        certify_selections(plans, rows, report, helpers, guards)
    except ValueError as exc:
        assert "other" in str(exc), exc
    else:
        raise AssertionError("Missing second selection plan accepted")
    assert report == original and not helpers and not guards, "Leaked partial selection publication"


late_failure()
print("PASS invalid second alias leaves the complete group untouched")
