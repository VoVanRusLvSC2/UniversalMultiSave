"""Parent aliases and reused labels in a read-only external library."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.external_widgets import persistent_widgets, retirement_reasons

header = "// 🧭\r\nint libA_gv_view; int libA_gv_modal; int libA_gv_label;"
def build(name):
    return """
void MakeNAME() {
    DialogCreate(1,1,1,1,1,false);
    DialogSetImage(DialogLastCreated(), "art.dds");
    libA_gv_NAME = DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(), 1, 1, 1, 0, 0, StringExternal("X"), false, false, 1.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(), "H", PlayerGroupAll());
    libA_gv_label = DialogControlLastCreated();
}
""".replace("NAME", name)
body = build("view")+build("modal")
def check(source):
    tree=index(header+"\n"+source)
    assert not tree["errors"]
    return persistent_widgets(tree,index("void Reset(){}")),retirement_reasons(tree,header,source,"LibA")

live, reasons=check(build("view"))
assert live=={"libA_gv_view":"Dialog","libA_gv_label":"Control"},live
assert not reasons
# A setter with an opaque nested argument may create another dialog or yield.
unsafe=build("view").replace('"art.dds"', "OtherFactory()")
assert "libA_gv_label" not in check(unsafe)[0]
body+="// 🛰️\r\nvoid Close(){ DialogDestroy(libA_gv_modal); }\r\n"
live,reasons=check(body)
assert live=={"libA_gv_view":"Dialog"},live
assert "libA_gv_view" not in reasons
assert "libA_gv_modal via DialogDestroy in Close (LibA.galaxy:20)" in reasons["libA_gv_label"],reasons
body+="void Exit(){ DialogDestroy(libA_gv_view); }"
live,reasons=check(body)
assert not live and "in Close" in reasons["libA_gv_label"] and "in Exit" in reasons["libA_gv_label"]
print("PASS external label constructors follow dialog image setters, both retiring parents and UTF-16 locations")
