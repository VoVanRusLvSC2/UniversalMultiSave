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
