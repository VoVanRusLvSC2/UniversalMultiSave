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

# Last label in a helper. The caller may pass through transparent loops
# before another helper definitely replaces the control cursor.
terminal=source.replace("    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);\n}", "}")
following="""
void Next(){
    int i;
    const int stop=2;
    i=1;
    for (;i<=stop;i+=1) {
        DialogControlCreate(gv_panel.dlg,c_triggerControlTypeImage);
    }
}
"""
terminal=following+terminal.replace("    Render();","    Render();\n    Next();")
assert project(terminal).count("gv_umsCaption48_")==2
_, checked=generate(project(terminal),[],[],expanded=True)
for path in ("gv_panel.button","gv_panel.art","gv_umsCaption48_"):
    assert "LiveControl48\tControl\t"+path in checked,checked
for changed in (
    terminal.replace("stop=2","stop=0"),
    terminal.replace("stop=2","stop=RandomInt(0,2)"),
    terminal.replace("i=1;","i=3;"),
    terminal.replace("i=1;","Next();i=1;"),
    terminal.replace("i=1;","Use(DialogControlLastCreated());i=1;"),
    terminal.replace("    Next();","    Wait(0.1,c_timeGame);Next();"),
    terminal.replace("i<=stop","i<=stop && Unknown()"),
    terminal.replace("        DialogControlCreate","        break; DialogControlCreate"),
):
    assert project(changed)==changed
print("PASS terminal captions, first iteration, recursive calls and stale cursor reads")

def direct(text):
    tree=index(text)["widgets"]
    return {tree["widgetOwners"][row[0]][0] for row in tree["rawControls"]}

handoff=following+"""
int gv_icon;
void Emit(){
    DialogControlCreate(17,c_triggerControlTypeImage);
    gv_icon=DialogControlLastCreated();
    Next();
    Use(DialogControlLastCreated());
}
"""
assert "gv_icon" in direct(handoff)
for change in ("stop=0", "stop=RandomInt(0,2)"):
    assert "gv_icon" not in direct(handoff.replace("stop=2", change))
assert "gv_icon" not in direct(handoff.replace("i=1;", "i=1;Use(DialogControlLastCreated());"))
print("PASS scalar handoff through an independent constructor loop")

def through_helper(body):
    prefix="void Change(int id){"+body+"}\nvoid Update(int n){Change(n); }\n"
    text=prefix+source.replace("    Render();","    Update(9);Render();")
    return index(project(text))["widgets"]["callerOwners"]

assert len(through_helper("DialogControlSetEnabled(id,PlayerGroupAll(),false);"))==2
for body in ("DialogCreate(50,50,c_anchorTop,0,0,false);",
             "DialogControlSetEnabled(id,Unknown(),true);",
             "DialogControlSetEnabled(id,PlayerGroupAll());",
             "Wait(1,c_timeGame);", "Update(id);"):
    assert not through_helper(body),body
print("PASS ownership across nested stock setters and rejection of changed or opaque parents")

handoff="""
int[3] gv_icon;
int[3] gv_host;
void Populate(int window,int i){
    int offset;
    offset=3;
    DialogControlCreate(window,c_triggerControlTypeLabel);
}
void Emit(){
    int i;
    for(i=0;i<3;i+=1){
        DialogControlCreate(17,c_triggerControlTypeImage);
        gv_icon[i]=DialogControlLastCreated();
        DialogCreate(40,40,c_anchorTop,0,0,false);
        gv_host[i]=DialogLastCreated();
        Populate(gv_host[i],i);
    }
}
"""
assert "gv_icon[]" in direct(handoff)
for old,new in (("gv_host[i]=", "gv_host[0]="),("Populate(gv_host[i],i)", "Populate(gv_host[i],Next())"),
                ("DialogControlCreate(window", "Use(DialogControlLastCreated());DialogControlCreate(window"),
                ("DialogCreate(40", "DialogCreate(Next()")):
    assert "gv_icon[]" not in direct(handoff.replace(old,new)),old
print("PASS indexed window handoff with independent builder and fixed local selector")

overlay="""    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),90,90,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeBorder,false,Color(100,100,100),c_triggerBlendModeNormal);
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_panel.button,c_anchorTop,0,0);
"""
with_image=source.replace("    libNtve_gf_CreateDialogItemLabel",overlay+"    libNtve_gf_CreateDialogItemLabel")
kept=project(with_image)
assert kept.count("gv_umsOverlay49_")==2 and project(kept)==kept
assert clean.split("gv_umsCaption48_")[1][:16] in kept
for extra in ("Use(DialogControlLastCreated());", "Wait(1,c_timeGame);"):
    assert "gv_umsOverlay49_" not in project(with_image.replace(overlay,overlay+extra))
print("PASS anonymous stock image retention, stable caption IDs and cursor guards")
