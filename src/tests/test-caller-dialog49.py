"""Private startup calls retain the active parent and anonymous caption exactly once."""
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate
from ums_scenario.analysis.overwritten_controls import retain_controls
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.verification.live_owners import verify_live_owners

source="""
trigger gt_start;
struct Panel { int dlg; int button; int art; };
Panel gv_panel;
void Render(){
    DialogControlCreate(gv_panel.dlg,c_triggerControlTypeButton);
    gv_panel.button=DialogControlLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_panel.art=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,20,c_anchorTop,0,0,StringExternal("caption"),Color(100,100,100),false,0.0);
    libNtve_gf_SetDialogItemStyle(DialogControlLastCreated(),"Caption",PlayerGroupAll());
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_panel.button,c_anchorBottom,0,0);
    DialogControlSetPositionRelative(gv_panel.art,PlayerGroupAll(),c_anchorTop,gv_panel.button,c_anchorCenter,0,0);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
}
bool Start(bool testConds,bool runActions){
    if (!runActions){return true;}
    DialogCreate(PlayerGetPropertyInt(1,c_playerPropMinerals),200,c_anchorTop,0,0,true);
    gv_panel.dlg=DialogLastCreated();
    Render();
    return true;
}
void Register(){
    gt_start=TriggerCreate("Start");
    TriggerAddEventMapInit(gt_start);
}
void InitMap(){Register();}
"""
def project(text):
    return retain_controls({},text)

clean=project(source)
assert clean.count("gv_umsCaption48_")==2 and project(clean)==clean
assert clean.count('StringExternal("caption")')==1
tree=index(clean)
assert len(tree["widgets"]["callerOwners"])==2
code,report=generate(clean,[],[],expanded=True)
assert "LiveControl48\tControl\tgv_panel.art" in report,report
assert "LiveControl48\tControl\tgv_panel.button" in report,report
assert "LiveControl48\tControl\tgv_umsCaption48_" in report,report
stream=list(tokens(code))
verify_live_owners(stream,pairs(stream),report.splitlines())

for change in ("Render();Render();","Use(Render);Render();",'Log("Render");Render();'):
    bad=source.replace("    Render();","    "+change)
    assert not index(bad)["widgets"]["callerOwners"]
    assert project(bad)==bad
for change in ("Wait(1,c_timeGame);","Unknown();"):
    bad=source.replace("    Render();","    "+change+"Render();")
    assert not index(bad)["widgets"]["callerOwners"]
assert project(source.replace("gv_panel.art,PlayerGroupAll()", "gv_panel.art,GetGroup()"))==source.replace("gv_panel.art,PlayerGroupAll()", "gv_panel.art,GetGroup()")
print("PASS private setup calls, caption ownership, cursor escapes and duplicate invocations")
