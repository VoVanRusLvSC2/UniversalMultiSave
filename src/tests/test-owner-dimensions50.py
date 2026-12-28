"""An independent repair must not read the previous dialog cursor."""
from ums_scenario.analysis.scalar_widgets import scalar_families
from ums_scenario.frontend.recovery_ast import index

source = """
const int rows=3;
struct Panel {
    int window;
    int backing;
    int[4] captions;
};
Panel gv_panel;
void Build() {
    int i;
    const int limit=rows;
    const int step=1;
    DialogCreate(480, 40*rows, c_anchorCenter,0,0,true);
    gv_panel.window=DialogLastCreated();
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),DialogGetWidth(DialogLastCreated()),DialogGetHeight(DialogLastCreated()),c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_panel.backing=DialogControlLastCreated();
    i=1;
    for(;(step>=0 && i<=limit)||(step<0 && i>=limit);i+=step){
        libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),DialogGetWidth(DialogLastCreated())-20,40,c_anchorTopLeft,10,(i-1)*40,StringToText(""),ColorWithAlpha(0,0,0,0),false,2.0);
        gv_panel.captions[i]=DialogControlLastCreated();
    }
}
"""


def repairs(script):
    tree=index(script)
    assert not tree["errors"]
    observed={name:kind for name,kind,_ in tree["widgets"]["registrations"]}
    loops={}
    families=scalar_families(script,tree,observed,[],loop_children=loops)
    return families, loops


families, loops=repairs(source)
owner, start, end, label = loops["gv_panel.captions[]"]
assert (owner,start,end)==("gv_panel.window",1,4)
image=families["gv_panel.backing"][1].replace(" ","")
assert "(gv_panel.window,480,120," in image
assert "(gv_panel.window, 460, 40," in label and "i0 - 1" in label
assert "DialogLastCreated" not in label+image and "DialogGet" not in label+image

for changed in (
    source.replace("DialogCreate(480,", "DialogCreate(rows*200000000,"),
    source.replace("DialogSetImageVisible(DialogLastCreated(),false);",
                   "DialogSetSize(DialogLastCreated(),200,200);"),
    source.replace("DialogGetWidth(DialogLastCreated())","DialogGetWidth(gv_panel.window)"),
    source.replace("void Build()", "void Build(int width)").replace("DialogCreate(480,", "DialogCreate(width,"),
    source.replace("void Build()", "int DialogGetWidth(int d){return 5;} void Build()"),
):
    families, loops = repairs(changed)
    assert not loops and "gv_panel.backing" not in families, changed
print("PASS static dialog dimensions in independent scalar and loop repairs, dynamic cases rejected")
