"""Only named, generation-checked parents can bridge a wait in editable scripts."""
from pathlib import Path
from xml.etree import ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.frontend.recovery_ast import index


def bind(source):
    files = {Path("scene.galaxy"):source}
    state = scan_scripts(ET.fromstring("<TriggerData><Root/></TriggerData>"), "", files)
    return state, next(iter(files.values()))


source = """
// 🌐 UI
int gv_dialog;
int gv_front;
int gv_back;
int gv_icon;
void Show() {
    DialogCreate(450,300,c_anchorCenter,0,0,false);
    gv_dialog = DialogLastCreated();
    DialogSetImageVisible(gv_dialog,false);
    DialogSetVisible(gv_dialog,PlayerGroupAll(),true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),10,10,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);
    gv_front = DialogControlLastCreated();
    Wait(0.5,c_timeGame);
    libNtve_gf_CreateDialogItemImage(gv_dialog,15,10,c_anchorCenter,0,0,StringToText(""),"button.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);
    gv_back = DialogControlLastCreated();
    Wait(0.1,c_timeGame);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),20,10,c_anchorCenter,0,0,StringToText(""),"icon.dds",c_triggerImageTypeNormal,false,Color(1,1,1),c_triggerBlendModeNormal);
    gv_icon = DialogControlLastCreated();
}
void Drop(){ DialogDestroy(gv_dialog); }
"""
state, generated = bind(source)
assert len([x for x in state.warnings if x.startswith("DelayedParent48\t")])==1
assert "CreateDialogItemImage(gv_dialog,20," in generated
assert "CreateDialogItemImage(DialogLastCreated(),10," in generated
assert "UMSL47_Claim(" in generated
assert not index(generated)["errors"]

# A library can own the dialog too. Only a recognized registered global
# qualifies, regardless of how the syntax pass spells the identifier.
for prefix, accepted in (("libMyUI_gv_", True), ("local_", False)):
    candidate = source.replace("gv_", prefix)
    result, output = bind(candidate)
    assert any(w.startswith("DelayedParent48\t") for w in result.warnings) == accepted
    assert (f"CreateDialogItemImage({prefix}dialog,20," in output) == accepted

# Reject an ambiguous path before and after the sibling. An unrelated creator
# in a nested function also invalidates the previously selected parent.
for before in ("Other();", "DialogCreate(1,1,c_anchorCenter,0,0,false);",
               "gv_dialog=other;", "if (b) { Other(); }"):
    changed = source.replace("Wait(0.1", before+"\n    Wait(0.1")
    assert not index(changed)["widgets"]["delayedParents"]
    assert "CreateDialogItemImage(DialogLastCreated(),20," in bind(changed)[1]
for changed in (
    source.replace("gv_dialog,15,", "other,15,"),
    source.replace("gv_dialog,15,", "DialogLastCreated(),15,"),
    source.replace("Wait(0.5,c_timeGame);", ""),
    source.replace("Wait(0.1", "Other(); Wait(0.1")+
        "void Other(){ Nested(); } void Nested(){ DialogCreate(1,1,c_anchorCenter,0,0,false); }",
    source+"void Wait(fixed n,int clock){}",
):
    assert not index(changed)["widgets"]["delayedParents"]
assert "CreateDialogItemImage(DialogLastCreated(),20," in bind(source.replace("DialogDestroy(gv_dialog);","DialogDestroyAll();"))[1]
print("PASS delayed sibling binding, unicode offsets, hidden wait, shadowed owner and intervening effects")

private = """
trigger pending = null;
void Animate() {
    if (pending == null) {
        pending = TriggerCreate("AnimateCallback");
    }
    TriggerExecute(pending, false, false);
}
bool AnimateCallback(bool testConds, bool runActions) {
    DialogControlFadeTransparency(gv_front, PlayerGroupAll(), 1.0, 50.0);
    return true;
}
"""
via_callback = private + source.replace("Wait(0.5", "Animate(); Wait(0.5")
assert index(via_callback)["widgets"]["delayedParents"]
assert "CreateDialogItemImage(gv_dialog,20," in bind(via_callback)[1]
for unsafe in ("DialogCreate(1,1,c_anchorCenter,0,0,false);", "Wait(0.1,c_timeGame);",
               "DialogDestroy(gv_dialog);", "Unresolved();"):
    other = via_callback.replace("return true;", unsafe+" return true;")
    assert not index(other)["widgets"]["delayedParents"]
    assert "CreateDialogItemImage(DialogLastCreated(),20," in bind(other)[1]
assert not index(via_callback+"void More(){ TriggerExecute(pending,false,false); }")["widgets"]["delayedParents"]
print("PASS private dispatch only crosses a verified non-yielding presentation callback")
