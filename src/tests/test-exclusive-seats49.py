"""An if/else handoff inside one player iteration is a single writer."""
from ums_scenario.compiler.live_owners import guarded_children
from ums_scenario.frontend.recovery_ast import index
src="""
int gv_panel;
int[16] gv_button;
void Setup() {
 int seat;
 playergroup group;
 DialogCreate(500,400,c_anchorCenter,0,0,true);
 gv_panel=DialogLastCreated();
 Foreign();
 group=PlayerGroupActive();
 seat=-1;
 while(true) {
    seat=PlayerGroupNextPlayer(group,seat);
    if(seat<0){break;}
    if(seat>2) {
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
        gv_button[seat]=DialogControlLastCreated();
    } else {
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
        gv_button[seat]=DialogControlLastCreated();
    }
 }
}
"""

def guarded(text):
    tree = index(text)
    assert not tree["errors"]
    fields = {"gv_panel": "Dialog", "gv_button[i0]": "Control"}
    dims = {"gv_button[i0]": [("i0", 16)]}
    owners, raw, report = {}, {}, []
    guarded_children(tree, fields, dims, {"gv_panel": "Build();"},
                     {"gv_panel": ("Build();", 0, text.index("gv_panel=DialogLastCreated();") + len("gv_panel=DialogLastCreated();"))},
                     owners, raw, report, text)
    return raw, report


raw, report = guarded(src)
assert raw == {"gv_button[i0]": "c_triggerControlTypeButton"}, (raw, report)
assert "CursorGuard49\tControl\tgv_button[i0]\tgv_panel" in report
for old, new in (("else {", "if(seat<3){"), ("if(seat>2)", "seat+=1; if(seat>2)"),
                 ("if(seat>2)", "Change(group); if(seat>2)"),
                 ("if(seat>2)", "seat=1; if(seat>2)"),
                 ("if(seat<0)", "if(seat==0)"), ("PlayerGroupActive()", "Unknown()"),
                 ("gv_button[seat]", "gv_button[other]"),
                 ("c_triggerControlTypeButton", "c_triggerControlTypeImage"),
                 ("Foreign();", "DialogDestroy(gv_panel);")):
    assert not guarded(src.replace(old, new, 1))[0], new
print("PASS exclusive seat writes retain cursor proof and reject overlapping assignments")
