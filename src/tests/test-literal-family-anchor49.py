"""Later layout passes must not confuse cells or duplicate writers."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate

source="""
int gv_window;
int[4] gv_icon;
int[4] gv_text;
void Preset(){
    DialogCreate(200,150,c_anchorTop,0,0,false);
}
void Init(){
    Preset();
    gv_window=DialogLastCreated();
}
void Build(int i){
    DialogControlCreate(gv_window,c_triggerControlTypeImage);
    gv_icon[i]=DialogControlLastCreated();
    DialogControlCreate(gv_window,c_triggerControlTypeLabel);
    gv_text[i]=DialogControlLastCreated();
}
void Arrange(){
    DialogControlSetPositionRelative(gv_text[1],PlayerGroupAll(),c_anchorTop,gv_icon[1],c_anchorTop,0,1);
    DialogControlSetPositionRelative(gv_text[2],PlayerGroupAll(),c_anchorTop,gv_icon[2],c_anchorTop,0,1);
}
"""
def anchors(text):
    facts=index(text)["widgets"]
    return [(facts["widgetOwners"][i][0],host) for i,host in facts["relativeControls"]]
assert anchors(source)==[("gv_text[]","gv_icon[]")],anchors(source)
for bad in (source.replace("gv_icon[2]","gv_icon[1]"),
            source.replace("gv_icon[1]","gv_text[1]"),
            source.replace("[2]","[Cursor()]"),
            source.replace("gv_icon[i]=DialogControlLastCreated();","gv_icon[i]=DialogControlLastCreated();gv_icon[i]=DialogControlLastCreated();")):
    assert not anchors(bad), anchors(bad)
code,report=generate(source,(),(),expanded=True)
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.parser.lexer import tokens, pairs
for path in ("gv_icon[i0]", "gv_text[i0]"):
    assert "Supported\tControl\t"+path+"\t" in report
stream=list(tokens(code))
verify_live_owners(stream,pairs(stream),report.splitlines())
assert not index(code)["errors"]
_,wrong=generate(source.replace("gv_icon[2]","gv_icon[1]"),(),(),expanded=True)
assert "Supported\tControl\tgv_text[i0]" not in wrong
print("PASS same-slot relative placement, mixed hosts, duplicate writers and generated owner checks")
