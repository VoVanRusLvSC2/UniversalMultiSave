"""Anonymous labels must use the control registry across game sessions."""
from ums_scenario.analysis.scroll_labels import publish_scroll_labels
from ums_scenario.analysis.frame_controls import FrameControls
from ums_scenario.compiler.worker import wait_worker

source = """int gv_panel;
bool gt_Move_Func (bool testConds, bool runActions) {
    // Variable Declarations
    int lv_y;
    // Variable Initialization
    // Actions
    if (!runActions) { return true; }
    Wait(0.5,c_timeGame);
    DialogCreate(300,200,c_anchorCenter,0,0,true);
    gv_panel = DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),300,200,c_anchorCenter,0,1200,StringExternal("Story"),ColorWithAlpha(0,0,0,0),false,2.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Style",PlayerGroupAll());
    DialogSetVisible(gv_panel,PlayerGroupAll(),true);
    lv_y = 1;
    while (lv_y < 60) {
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorCenter,0,lv_y);
        Wait(0.03,c_timeReal);
        lv_y += 1;
    }
    DialogDestroy(gv_panel);
    return true;
}
"""


def check(text):
    changed=publish_scroll_labels(text,())
    assert changed!=text
    assert publish_scroll_labels(changed,())==changed
    controls=FrameControls.from_sources([changed])
    field,=controls.controls
    assert changed.index("int "+field+";") < changed.index("bool gt_Move_Func")
    assert field.startswith("gv_umsScroll50_")
    slots={}
    code=wait_worker("gt_Move_Func", changed.split("{",1)[1].rsplit("}",1)[0],1,
                     code=changed, frame_controls=controls, inferred_slots=slots)[0]
    (alias,slot,parent),=slots[1]
    assert slot=="uwDatacontrol1" and parent==field
    assert alias+"="+slot+"[uwSlot];" in code
    assert slot+"[uwSlot]="+alias+";" in code
    assert "DialogControlSetPosition("+alias+"," in code
    assert "uwScrollControl" not in code
    return field


field=check(source)
for bad in (source.replace('StringExternal("Story")', 'StoryFactory()'),
            source.replace("Style\",PlayerGroupAll()", "Style\",Unsafe()"),
            source.replace("lv_y = 1;", "lv_y = Start();"),
            source.replace("gv_panel,PlayerGroupAll()", "gv_other,PlayerGroupAll()"),
            source.replace("lv_y = 1;", "CreateNewLabel(); lv_y = 1;"),
            source.replace("lv_y < 60","Advance()"),
            source+source[source.index("bool gt_Move"):].replace("gt_Move","gt_Other")):
    assert publish_scroll_labels(bad,())==bad
assert publish_scroll_labels(source,["int "+field+";"])==source
assert publish_scroll_labels(source,["void Wait(){}"])==source
# Constructor replay must stop before any loop or local frame transfer.
from ums_scenario.compiler.dialogs import project_families
counted=source.replace("while (lv_y < 60)", "for (; lv_y < 60; lv_y += 1)").replace("        lv_y += 1;", "")
bound=publish_scroll_labels(counted,())
recipe=project_families(bound)[0]["gv_panel"]
assert "DialogCreate(" in recipe and field+" = DialogControlLastCreated();" in recipe
assert "Wait(" not in recipe and "lv_umsScroll50_" + field.split("_")[-1]+" =" not in recipe
assert "DialogControlSetPosition(" not in recipe and "DialogDestroy(" not in recipe
assert "gv_panel" not in project_families(bound.replace("lv_y < 60","Advance()"))[0]
record=counted.replace("int gv_panel;", "struct Panel { int lv_frame; };\nPanel gv_ui;").replace("gv_panel","gv_ui.lv_frame")
record=record.replace("DialogSetVisible(gv_ui.lv_frame,PlayerGroupAll()", "DialogSetVisible(DialogLastCreated(),gv_audience")
published=publish_scroll_labels(record,())
builders, children, _=project_families(published)
assert "gv_ui.lv_frame" in builders and len(children)==1
parent, child=next(iter(children.values()))
assert parent=="gv_ui.lv_frame" and "SetDialogItemStyle" in child
assert "Wait(" not in child and "DialogControlSetPosition(" not in child
assert not project_families(published.replace("lv_y < 60", "Next()"))[1]
print("Verified scroll frame uses a control key and reconstruction excludes timed actions")
