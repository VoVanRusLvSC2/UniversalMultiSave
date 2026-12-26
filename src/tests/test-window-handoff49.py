"""Window handoffs must leave the preceding control cursor untouched."""
from ums_scenario.frontend.recovery_ast import index

create = "DialogControlCreate(gv_win,c_triggerControlTypePulldown);"
read = "gv_other=DialogControlLastCreated();"



def proven(target, next_control=create):
    source = f"""
struct Record {{ int window; }};
Record[8] gv_slots;
int gv_win;
int gv_pic;
int gv_other;
void Build(int i){{
    DialogControlCreate(gv_win,c_triggerControlTypeLabel);
    gv_pic=DialogControlLastCreated();
    DialogCreate(80,40,c_anchorCenter,0,0,false);
    {target}=DialogLastCreated();
    {next_control}
    {read}
}}
"""
    tree = index(source)
    assert not tree["errors"]
    w = tree["widgets"]
    return any(w["widgetOwners"][row[0]][0] == "gv_pic" for row in w["rawControls"])


assert proven("gv_win")
assert proven("gv_slots[i].window")
assert proven("gv_slots[2].window")
assert not proven("gv_slots[Other()].window")
assert not proven("gv_slots[DialogControlLastCreated()].window")
assert not proven("gv_slots[i].window", "")
print("PASS indexed window handoffs and unsafe cursor reads")
