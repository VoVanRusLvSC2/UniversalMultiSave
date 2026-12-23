"""Only replay direct, side-effect-free UI constructors from Recovery nodes."""
from ums_scenario.analysis.ui_factory import image_builders

source = """
struct Row { int panel; int icon; };
Row[3] views;
void MakePanel(string art, int width) {
    DialogCreate(640, 480, c_anchorCenter, 0, 0, true); /* keep */
    libNtve_gf_CreateDialogItemImage(
        DialogLastCreated(), width, art, StringToText("width, art; // 🛰"));
}
void Open(int slot, int other) {
    MakePanel(
        "file,;.dds", -355);
    // acquire handles
    views[slot].panel = DialogLastCreated(); views[slot].icon = DialogControlLastCreated();
}
"""
rows = image_builders(source)
assert list(rows)==["views[i0].panel"],rows
body=rows["views[i0].panel"]
assert 'DialogLastCreated(), -355, "file,;.dds", StringToText("width, art; // 🛰")' in body
assert "views[i0].icon=DialogControlLastCreated();" in body
for change in (
    source.replace("-355","Reward()"),
    source.replace("width, art,","width, Reward(),"),
    source.replace("DialogCreate(","GrantOnce(); DialogCreate("),
    source.replace("DialogCreate(","if (true) DialogCreate("),
    source.replace("views[slot].icon","views[other].icon"),
    source.replace("views[slot].panel","Wait(1.0, c_timeGame); views[slot].panel"),
    source.replace("// acquire handles","if (true)"),
    source.replace("// acquire handles","views[slot].panel = DialogLastCreated();"),
    source.replace("void Open","void DialogCreate(){} void Open"),
    source.replace("// acquire handles","Row[3] views;"),
    source.replace("void MakePanel","int MakePanel").replace('🛰"));','🛰")); return Reward();'),
):
    assert not image_builders(change),change
print("PASS AST image factory with custom names, multiline and UTF-8 literals, guarded aliases and rejected rewards")
