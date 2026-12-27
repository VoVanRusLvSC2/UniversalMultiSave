"""An anchored literal cell may be independent of other array owners."""
from ums_scenario.analysis.overwritten_controls import retain_controls
from ums_scenario.frontend.recovery_ast import index

source = """// \U0001FA9F
int[5] gv_parts;
int gv_anchor;
void InitGlobals() {
    int cursor=0;
    while (cursor<5) {
        gv_parts[cursor]=c_invalidDialogControlId;
        cursor+=1;
    }
}
void Build() {
    DialogControlCreate(3,c_triggerControlTypeImage);
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_anchor,c_anchorTop,0,0);
    gv_parts[1]=DialogControlLastCreated();
    DialogControlCreate(4,c_triggerControlTypeLabel);
    gv_parts[2]=DialogControlLastCreated();
    DialogControlSetVisible(gv_parts[1],PlayerGroupAll(),false);
}
"""
out = retain_controls({},source)
assert "gv_umsCell49_" in out and "gv_parts[1]" not in out, index(source)["widgets"]["literalCells"]
assert "if (cursor==1)" in out and "gv_parts[2]" in out
assert not index(out)["errors"]
assert retain_controls({},out)==out
for suffix in ("void F(int i){Use(gv_parts[i]);}", "void F(){Use(gv_parts);}",
               "void F(){gv_parts[1]=0;}"):
    assert retain_controls({},source+suffix)==source+suffix
assert retain_controls({"other":"void F(){Use(gv_parts[1]);}"},source)==source
print("PASS relative literal cells preserve clears and reject indexed readers, reassignments and includes")

from ums_scenario.compiler.live_owners import resolve

program = """
int[5] gv_host;
int gv_image;
void Init() {
    DialogCreate(50,60,c_anchorCenter,0,0,false);
    gv_host[1]=DialogLastCreated();
    DialogCreate(40,40,c_anchorCenter,0,0,false);
    gv_host[3]=DialogLastCreated();
    DialogControlCreate(gv_host[1],c_triggerControlTypeImage);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    gv_image=DialogControlLastCreated();
}
"""
def owners(s):
    return resolve(index(s),{"gv_host[i0]":"Dialog","gv_image":"Control"},
                   {"gv_host[i0]":[("i0",5)],"gv_image":[]})

assert owners(program).get("gv_image") == "gv_host[1]", owners(program)
for slot in ("0","5","-1","1+0"):
    assert not owners(program.replace("Create(gv_host[1]",f"Create(gv_host[{slot}]"))
assert not owners(program.replace("gv_host[3]=", "gv_host[1]="))
print("PASS direct literal ownership requires an allocated unambiguous in-bounds dialog")

def inventory(source):
    widgets=index(source)["widgets"]
    return {widgets["widgetOwners"][i][0] for i,*_ in widgets["rawControls"]}

colors="""
int gv_image;
void Init() {
    DialogControlCreate(3,c_triggerControlTypeImage);
    gv_image=DialogControlLastCreated();
    libNtve_gf_SetDialogItemDesaturationColor(DialogControlLastCreated(),Color(127*100/255,0,0),PlayerGroupAll());
}
void Inspect() {
    int copy;
    copy=gv_image;
}
void AnotherScope() {
    int copy;
    Use(copy);
}
"""
assert "gv_image" in inventory(colors)
assert "gv_image" not in inventory(colors.replace("copy=gv_image;", "copy=gv_image; Use(copy);"))
for unsafe in ("1/0","1/F()","1*G()"):
    assert "gv_image" not in inventory(colors.replace("127*100/255",unsafe))
print("PASS constant color arithmetic and unused local references require closed AST uses")
