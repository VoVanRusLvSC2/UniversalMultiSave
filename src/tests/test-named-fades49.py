"""A new constructor must take the cursor before any implicit read."""
from ums_scenario.frontend.recovery_ast import index


def tracked(body):
    facts = index(body)["widgets"]
    return any(facts["widgetOwners"][i][0] == "gv_items[]" for i, *_ in facts["rawControls"])


source = """
int[4] gv_items;
int host;
void Build(){
    DialogControlCreate(host,c_triggerControlTypeButton);
    gv_items[3]=DialogControlLastCreated();
    DialogControlFadeTransparency(gv_items[1],PlayerGroupAll(),0.0,100.0);
    Wait(0.2,c_timeGame);
    DialogControlFadeTransparency(gv_items[2],PlayerGroupAll(),0.7,0.0);
    DialogControlCreate(host,c_triggerControlTypeLabel);
}
"""
assert tracked(source)
for old, new in (
    ("gv_items[2]", "DialogControlLastCreated()"),
    ("gv_items[2]", "gv_items[Next()]"),
    ("0.2", "Delay()"),
    ("Wait", "CustomWait"),
    ("host,c_triggerControlTypeLabel", "DialogControlLastCreated(),c_triggerControlTypeLabel"),
    ("DialogControlCreate(host,c_triggerControlTypeLabel);", ""),
):
    assert not tracked(source.replace(old, new)), new
print("PASS named fades and cursor replacement")
