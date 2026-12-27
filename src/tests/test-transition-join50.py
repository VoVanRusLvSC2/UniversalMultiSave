"""Conditional scene layers must not leak the implicit control through a join."""
from ums_scenario.frontend.recovery_ast import index

source = """
struct Layers { int front; int back; };
Layers gv_layers;
int gv_window;
trigger gv_skip;
bool Draw(bool visible) {
    DialogControlCreate(gv_window,c_triggerControlTypeImage);
    gv_layers.front=DialogControlLastCreated();
    DialogControlFadeTransparency(gv_layers.front,PlayerGroupAll(),0.0,0.0);
    DialogControlSetFullDialog(DialogControlLastCreated(),PlayerGroupAll(),true);
    Wait(5.5,c_timeGame);
    TriggerEnable(gv_skip,true);
    if(visible) {
        DialogControlFadeTransparency(gv_layers.front,PlayerGroupAll(),5.0,100.0);
        Wait(6.0,c_timeGame);
        DialogControlCreate(gv_window,c_triggerControlTypeImage);
        gv_layers.back=DialogControlLastCreated();
        DialogControlSetFullDialog(gv_layers.back,PlayerGroupAll(),true);
        DialogControlFadeTransparency(gv_layers.back,PlayerGroupAll(),0.0,100.0);
    }
    return true;
}
"""


def collected(code):
    tree=index(code)
    assert not tree["errors"]
    facts=tree["widgets"]
    return {facts["widgetOwners"][i][0] for i,*_ in facts["rawControls"]}


assert collected(source)=={"gv_layers.front","gv_layers.back"}, collected(source)
assert not collected(source.replace("return true;", "Use(DialogControlLastCreated());return true;"))
assert not collected(source.replace("return true;", "Unknown();return true;"))
for old,new in (
    ("Wait(5.5", "Wait(1,c_timeGame);Wait(5.5"),
    ("Wait(6.0", "Wait(Unknown()"),
    ("gv_skip,true", "DialogControlLastCreated(),true"),
    ("if(visible)", "if(Unknown())"),
    ("return true;", "else {Use(DialogControlLastCreated());}return true;"),
    ("front,PlayerGroupAll(),5.0", "back,PlayerGroupAll(),5.0"),
):
    assert "gv_layers.front" not in collected(source.replace(old,new)),new
assert "gv_layers.back" not in collected(source.replace("if(visible)", "while(visible)"))
assert "gv_layers.front" not in collected(source+"void TriggerEnable(trigger t,bool v){}")

# Only the library image factory seeds a per-seat blend journal at birth.
from ums_scenario.verification.graph_controls import covered_operations

blend = "libNtve_gf_SetDialogItemBlendMode"
factory = "libNtve_gf_CreateDialogItemImage"
assert blend in covered_operations("Image", [factory], [])
for makers in (["DialogControlCreate"], ["DialogControlCreateFromTemplate"], [factory,"Other"]):
    assert blend not in covered_operations("Image", makers, [])
