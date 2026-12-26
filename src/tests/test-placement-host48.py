"""An indexed relative position can survive a temporary handle alias."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.live_owners import verify_live_owners

source = """int gv_win;
int[5][4] gv_icon;
int[5][4] gv_border;
void Build(int i,int j,int size){
    int local;
    DialogCreate(size,200,c_anchorCenter,0,0,false);
    gv_win=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    local=DialogControlLastCreated();
    gv_icon[i][j]=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,local,c_anchorBottom,0,0);
    gv_border[i][j]=DialogControlLastCreated();
}
"""

def routes(script):
    code,report=generate(script,[],[],expanded=True)
    stream=list(tokens(code))
    verify_live_owners(stream,pairs(stream),report.splitlines())
    return {r.split("\t")[2] for r in report.splitlines() if r.startswith("LiveControl48\t")}


border="gv_border[i0][i1]"
assert border in routes(source)
for change in ("local=0;","i+=1;","if(i>2){local=0;}","Update(j++);"):
    assert border not in routes(source.replace("    DialogControlSetPositionRelative",change+" DialogControlSetPositionRelative"))
assert border not in routes(source.replace("gv_icon[i][j]","gv_icon[j][i]"))
assert border not in routes(source.replace("local=DialogControlLastCreated();","local=Unrelated();"))
print("PASS indexed placement alias requires adjacent matching reads and unchanged indices")

panel = """int gv_panel;
int gv_win;
int gv_border;
void Build(int width){
    gv_panel=DialogControlHookupStandard(c_triggerControlTypePanel,"UIContainer/Panel");
    DialogCreate(width,20,c_anchorTop,0,0,false);
    gv_win=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_panel,c_anchorBottom,0,0);
    gv_border=DialogControlLastCreated();
}
"""
assert "gv_border" in routes(panel)
assert "gv_border" not in routes(panel.replace('"UIContainer/Panel"', 'Unknown()'))
print("PASS standard frame anchor requires a proven layout binding")

from ums_scenario.analysis.overwritten_controls import retain_controls

loop="""// 🚀
trigger gt_Panel;
int gv_window;
int[5] gv_icons;
void Frame(int panel){
    DialogControlCreate(panel,c_triggerControlTypeImage);
}
void Window(int width){
    DialogCreate(width,20,c_anchorTop,0,0,false);
    gv_window=DialogLastCreated();
}
bool Build(bool t,bool r){
    int local;
    if(!r){return true;}
    Window(100);
    IntLoopBegin(1,4);
    for(;!IntLoopDone();IntLoopStep()){
        Frame(DialogLastCreated());
        local=DialogControlLastCreated();
        Frame(DialogLastCreated());
        DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,local,c_anchorBottom,0,0);
        gv_icons[IntLoopCurrentDeprecated()]=DialogControlLastCreated();
    }
    IntLoopEnd();
    local=0;
    return true;
}
void Register(){
    gt_Panel=TriggerCreate("Build");
    TriggerAddEventMapInit(gt_Panel);
}
void InitMap(){Register();}
"""
converted=retain_controls({},loop)
assert "int[5] gv_umsAnchor48_" in converted
assert "local=DialogControlLastCreated();" in converted and "local=0;" in converted
assert retain_controls({},converted)==converted
assert "gv_icons[i0]" in routes(converted)
for changed in (
    loop.replace("1,4","1,300"),
    loop.replace("IntLoopBegin(1,4)","IntLoopBegin(1,Limit())"),
    loop.replace("Frame(DialogLastCreated());","Frame(DialogLastCreated());IntLoopStep();",1),
    loop.replace("local=DialogControlLastCreated();","local=DialogControlLastCreated();Wait(1,c_timeGame);"),
    loop.replace("void Frame(int panel){","void Frame(int panel){IntLoopEnd();"),
    loop.replace("Register();","Register();Register();"),
    loop.replace("IntLoopCurrentDeprecated()","UnknownIndex()"),
    loop+"int IntLoopCurrentDeprecated(){return 1;}",
):
    assert retain_controls({},changed)==changed
print("PASS bounded startup loop mirrors each anchor independently without altering scratch reuse")

# Writeout affects the native label's presentation, not its identity.
# Use a live window so recreation does not depend on replaying a builder.
label = """int gv_window;
int gv_anchor;
int gv_caption;
void Build(int width, bool animate, fixed seconds){
    DialogCreate(width,20,c_anchorTop,0,0,false);
    gv_window=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_anchor=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorTop,0,0,StringToText(""),ColorWithAlpha(0,0,0,0),animate,seconds);
    gv_caption=DialogControlLastCreated();
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_anchor,c_anchorBottom,0,0);
}
"""
for mode in ("true", "animate", "false"):
    program = label.replace(",animate,seconds", f",{mode},seconds")
    assert {"gv_caption", "gv_anchor"} <= routes(program), mode
    code, report = generate(program, [], [], expanded=True)
    assert "LiveControl48\tControl\tgv_caption\tgv_window\tc_triggerControlTypeLabel" in report
    if mode == "false":
        assert "Supported\tControl\tgv_caption\tProjected stock control" in report
        assert "GraphAnchor49\tControl\tgv_caption\tgv_anchor" in report
        assert "GraphControl49\tControl\tgv_caption\tgv_window\tLabel\tlibNtve_gf_CreateDialogItemLabel\tDialogControlSetPositionRelative\t-" in report
    else:
        assert "Partial\tControl\tgv_caption\t" in report
        assert "escapes=['writeout']" in report
        assert "GraphControl49\tControl\tgv_caption\t" not in report
    assert "libNtve_gf_CreateDialogItemLabel(" not in code
assert "gv_caption" not in routes(label.replace("gv_anchor,c_anchorBottom", "Unknown(),c_anchorBottom"))
assert "gv_caption" not in routes(label.replace("gv_caption=DialogControlLastCreated();", "Wait(1,c_timeGame);gv_caption=DialogControlLastCreated();"))
print("PASS writeout label uses typed recreation without replaying the constructor or losing the anchor")

# A loop can run zero times. A LastCreated read inside it needs its own
# dominating constructor and cannot establish one after the loop.
grid = label.replace("int gv_caption;", "int gv_caption;\nint[4] gv_tiles;").replace(
    "    DialogCreate", "    int i;\n    int j;\n    DialogCreate").replace(
    "\n}", """
    i=1;
    for(;i<width;i+=1){
        j=1;
        for(;j<4;j+=1){
            DialogControlCreate(gv_window,c_triggerControlTypeImage);
            gv_tiles[j]=DialogControlLastCreated();
            DialogControlSetVisible(gv_tiles[j],PlayerGroupAll(),true);
        }
    }
}""")
assert {"gv_caption", "gv_anchor"} <= routes(grid)
for changed in (
    grid.replace("DialogControlCreate(gv_window", "DialogControlCreate(DialogControlLastCreated()"),
    grid.replace("j<4", "j<DialogControlLastCreated()"),
    grid.replace("gv_tiles[j]=", "Wait(1,c_timeGame);gv_tiles[j]="),
    grid.replace("gv_tiles[j]=", "if(width>0){Other();}gv_tiles[j]="),
    grid.replace("PlayerGroupAll(),true", "Unknown(),true"),
    grid.replace("i<width", "i<MaybeRead()") + "\nint MaybeRead(){return DialogControlLastCreated();}",
    grid.rstrip()[:-1] + "gv_tiles[0]=DialogControlLastCreated();}",
    grid.replace("DialogControlCreate(gv_window,c_triggerControlTypeImage);", ""),
):
    assert "gv_caption" not in routes(changed)
print("PASS nested grids never borrow the preceding caption or export a cursor across a zero-trip loop")

faded = label.replace("    libNtve_gf_CreateDialogItemLabel",
    "    DialogControlFadeTransparency(gv_anchor,PlayerGroupAll(),0.0,100.0);\n    libNtve_gf_CreateDialogItemLabel")
assert "gv_anchor" in routes(faded)
for changed in (faded.replace("Transparency(gv_anchor", "Transparency(other"),
                faded.replace("0.0,100.0", "Delay(),100.0"),
                faded.replace("PlayerGroupAll()", "Audience()", 1)):
    assert "gv_anchor" not in routes(changed)
print("PASS scalar fade crosses only a literal post-claim write to the same control and all players")
