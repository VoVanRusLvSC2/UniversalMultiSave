"""Only the saved branch builds a window. The list comes from the seat journal."""
from collections import Counter
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import observe_actions
from ums_scenario.verification.click_routes import verify_click_routes
from ums_scenario.verification.registered_controls import verify

source = """
struct Form { int view; int choice; };
Form gv_form;
trigger gt_pick;
void InitGlobals() {
    gv_form.view=c_invalidDialogId;
    gv_form.choice=c_invalidDialogControlId;
}
bool Pick(bool testConds,bool runActions){
    if(testConds){if(!((EventDialogControl() == gv_form.choice))){return false;}}
    if(!runActions){return true;}
    if(DialogControlGetSelectedItem(EventDialogControl(),EventPlayer())==2){return true;}
    return false;
}
void Build(bool show){
    if (show) {
        DialogCreate(300,120,c_anchorTop,0,20,true);
        gv_form.view=DialogLastCreated();
        DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
        DialogSetImageVisible(DialogLastCreated(),false);
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
        DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,20);
        DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),200,55);
        gv_form.choice=DialogControlLastCreated();
        DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Labels/A"));
        DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Labels/B"));
        DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    }
}
void FadeOut(){DialogControlFadeTransparency(gv_form.choice,PlayerGroupAll(),1.0,100.0);}
void InitMap(){
    gt_pick=TriggerCreate("Pick");
    TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeSelectionChanged);
}
"""
code,report=generate(source,[],[],expanded=True)
proof="ChildSelection69\tControl\tgv_form.choice\tgt_pick\tPick\tgv_form.choice\t1"
assert proof in report and "Supported\tControl\tgv_form.choice\t" in report, report[:1300]
assert "Labels/A" not in code and "Labels/B" not in code
assembled = observe_actions(source, {}, Counter(), {})+"\n"+code
def check(script, rows):
    stream=list(tokens(script))
    ends=pairs(stream)
    verify_click_routes(stream,ends,rows.splitlines())
    verify(stream,ends,rows.splitlines())
check(assembled,report)
icons = """
        libNtve_gf_CreateDialogItemImage(gv_form.view,20,20,c_anchorLeft,0,0,StringToText(""),"left",c_triggerImageTypeNormal,false,Color(10,20,30),c_triggerBlendModeNormal);
        gv_form.icons[1]=DialogControlLastCreated();
        libNtve_gf_CreateDialogItemImage(gv_form.view,20,20,c_anchorRight,0,0,StringToText(""),"right",c_triggerImageTypeNormal,false,Color(10,20,30),c_triggerBlendModeNormal);
        gv_form.icons[3]=DialogControlLastCreated();
"""
layered = source.replace("int choice;", "int choice; int[4] icons;").replace(
    "void InitGlobals() {", """void InitGlobals() {
    int i;
    for(i=0;i<4;i+=1){gv_form.icons[i]=c_invalidDialogControlId;}""").replace(
    "DialogControlCreate(", icons+"DialogControlCreate(")
def inspect(script):
    return generate(script,[],[],expanded=True)[1]
layers=inspect(layered)
assert "Supported\tControl\tgv_form.choice\t" in layers, layers[:1400]
assert "Supported\tControl\tgv_form.icons[i0]\t" in layers, layers[:1400]
for bad in (
    layered.replace("icons[3]","icons[1]"),
    layered.replace("icons[3]","icons[4]"),
    layered.replace("icons[3]","icons[index]"),
    layered.replace("gv_form.icons[3]=", "Wait(0,c_timeGame);gv_form.icons[3]="),
    layered+"void Other(){DialogControlCreate(gv_form.view,c_triggerControlTypeImage);gv_form.icons[0]=DialogControlLastCreated();}",
):
    assert "ChildSelection69\tControl\tgv_form.choice\t" not in inspect(bad)
print("PASS a list branch preserves the complete sparse sibling roster")
for old,new in (("EventTypeSelectionChanged", "EventTypeClick"),
                ("EventDialogControl() == gv_form.choice", "EventDialogControl() == other"),
                ("Labels/A","Labels/C")):
    changed=assembled.replace(old,new)
    assert changed!=assembled
    try:
        check(changed,report)
    except ValueError:
        continue
    raise AssertionError("Invalid selection accepted after changing "+old)
for bad in (source.replace("EventTypeSelectionChanged","EventTypeClick"),
            source.replace("void InitMap(){", "void InitMap(){TriggerAddEventDialogControl(gt_pick,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);"),
            source.replace("gv_form.choice=DialogControlLastCreated();","Wait(1,c_timeGame);gv_form.choice=DialogControlLastCreated();"),
            source+"void Leak(){Escape(gv_form.choice);}"):
    assert "Supported\tControl\tgv_form.choice\t" not in generate(bad,[],[],expanded=True)[1]
print("PASS conditional list, selected item event, label order and unproved escapes")
