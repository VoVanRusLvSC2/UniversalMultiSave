"""Map-local constants may identify a cell without rewriting the script."""
from ums_scenario.frontend.recovery_ast import index


def slots(seed="slot=2;", tail="", declaration="int slot;"):
    source = f"""
int gv_dialog;
int[5] gv_cell;
void Build(int player){{
    {declaration}
    {seed}
    DialogControlCreate(gv_dialog,c_triggerControlTypeImage);
    gv_cell[slot]=DialogControlLastCreated();
    DialogControlSetVisible(gv_cell[slot], PlayerGroupAll(), true);
    {tail}
}}
"""
    tree = index(source)
    assert not tree["errors"]
    return [(path, value) for path, value, _ in tree["widgets"]["literalSlots"]]


assert slots() == [("gv_cell[]", "2")]
assert slots("slot=0;") == [("gv_cell[]", "0")]
for seed in ("", "slot=player;", "slot=1;slot=2;", "if(player==1){slot=2;}", "slot=1;slot+=1;"):
    assert not slots(seed)
for tail in ("slot=3;", "slot-=1;", "Consume(slot);", "if(player==1){slot=3;}"):
    assert not slots(tail=tail)
assert not slots(declaration="")
print("PASS fixed control slots require a single dominating local seed and index-only uses")

staged = """
int gv_win;
int[5] gv_images;
void Build() {
    int cell;
    cell = 3;
    DialogControlCreate(gv_win,c_triggerControlTypeImage);
    Wait(0.0,c_timeGame);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,0);
    gv_images[cell]=DialogControlLastCreated();
}
"""
facts = index(staged)["widgets"]
assert not facts["literalSlots"] and not facts["registrations"]
assert facts["pendingControlSlots"] == [["gv_images[]", "3", staged.rindex("DialogControlLastCreated")]]
assert facts["unprovenGetters"][0][2] == facts["pendingControlSlots"][0][2]

from ums_scenario.verification.staged_children import pending_slots

report = ["Partial\tControl\tgv_images[i0]\tExisting control"]
pending_slots(staged, facts, report)
assert len(report) == 2
assert report[1].split("\t")[2:5] == ["gv_images[i0]", "3", "MapScript.galaxy:10"]
assert report[0].startswith("Partial\t")
