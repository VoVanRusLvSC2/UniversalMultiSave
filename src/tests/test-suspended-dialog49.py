"""Match local dialog lifetime by scoped creation, including UTF-16 offsets."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.widget_lifetime import suspended_dialogs

body = """
void F(){
    int win;
    DialogCreate(1,2,c_anchorCenter,0,0,false);
    win=DialogLastCreated();
    DialogControlCreate(win,c_triggerControlTypeImage);
    gv_a=DialogControlLastCreated();
    Wait(0.1,c_timeGame);
    DialogDestroy(win);
}
"""
header = "// 🪐\nint gv_a; int gv_b;\n"


def audit(source):
    text = header + source
    return list(suspended_dialogs(index(text), text, "library"))


first = audit(body)
assert len(first) == 1 and "library:6-11" in first[0], first
other = body.replace("F()", "G()").replace("gv_a", "gv_b")
assert {tuple(row.split("\t")[2:4]) for row in audit(body + other)} == {("gv_a", "F"), ("gv_b", "G")}
assert audit(body + other.replace("Wait(0.1,c_timeGame);", "")) == first
assert not audit(body.replace("DialogDestroy(win)", "win=0; DialogDestroy(win)"))
assert not audit(body.replace("Wait(0.1,c_timeGame);", ""))
assert all("multiple parent sites" in row for row in audit(body + other.replace("gv_b", "gv_a")))
print("PASS suspended dialog ownership across callbacks")
