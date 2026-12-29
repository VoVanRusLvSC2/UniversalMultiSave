"""An adjacent window can close a constructor before a later suspension."""
from ums_scenario.compiler.dialogs import project_families
from ums_scenario.fields import generate
from ums_scenario.verification.builder_surfaces import verify
from ums_scenario.parser.lexer import tokens, pairs

source = """
int gv_notice;
int gv_icon;
int gv_other;
int gv_options;
trigger gt_show;
trigger gt_option;
void InitGlobals() {
    gv_notice=c_invalidDialogId;
    gv_icon=c_invalidDialogControlId;
    gv_other=c_invalidDialogId;
    gv_options=c_invalidDialogControlId;
}
bool Show(bool testConds,bool runActions) {
    if(!runActions){return true;}
    DialogCreate(500,400,c_anchorCenter,0,0,true);
    gv_notice=DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    DialogSetFullscreen(DialogLastCreated(),true);
    DialogSetImageVisible(DialogLastCreated(),false);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),200,50,c_anchorTopLeft,50,50,StringToText(""),"x",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
    gv_icon=DialogControlLastCreated();
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,65.0);
    DialogControlSetFullDialog(DialogControlLastCreated(),PlayerGroupAll(),true);
    DialogCreate(200,150,c_anchorCenter,0,0,true);
    gv_other=DialogLastCreated();
    DialogSetFullscreen(DialogLastCreated(),true);
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),50,50,c_anchorCenter,0,0,StringToText(""),StringExternal("Next"),"");
    gv_options=DialogControlLastCreated();
    Wait(0.2,c_timeGame);
    return true;
}
bool Choice(bool testConds,bool runActions){
    int selected;
    if(!runActions){return true;}
    DialogControlSetEnabled(EventDialogControl(),PlayerGroupSingle(EventPlayer()),false);
    selected=EventDialogControl();
    if(selected==gv_options){Wait(1,c_timeGame);}
    else if(selected==gv_options){DialogSetVisible(gv_notice,PlayerGroupAll(),true);}
    return true;
}
void ShowInit(){gt_show=TriggerCreate("Show");TriggerAddEventMapInit(gt_show);}
void ChoiceInit(){gt_option=TriggerCreate("Choice");TriggerAddEventDialogControl(gt_option,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);}
void InitMap(){InitGlobals();ShowInit();ChoiceInit();}
"""


def groups(script):
    result = {}
    project_families(script, conditional=result)
    return result


assert groups(source).get("gv_notice")==["Show","gt_show",["gv_icon"]],groups(source)
assert "gv_notice" in groups(source.replace("selected=EventDialogControl();", "Wait(1,c_timeGame);selected=EventDialogControl();"))
adapter, report=generate(source, ("gv_notice","gv_other"), ("gv_icon","gv_options"), expanded=True)
assert "ConditionalWindow50\tDialog\tgv_notice" in report, [
    line for line in report.splitlines() if "gv_notice" in line or "gv_icon" in line]
stream=list(tokens(adapter))
verify(stream,pairs(stream),report.splitlines())

for where in ("gv_other=DialogLastCreated();", "gv_icon=DialogControlLastCreated();",
              "gv_notice=DialogLastCreated();", "selected=EventDialogControl();"):
    for extra in ("Wait(0.0,c_timeGame);","Opaque();"):
        assert "gv_notice" not in groups(source.replace(where,where+extra)),(where,extra)
for extra in ("Alias(DialogControlLastCreated());", "Unknown(gv_icon);",
              "DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);"):
    assert "gv_notice" not in groups(source.replace("gv_other=DialogLastCreated();",
                                                   "gv_other=DialogLastCreated();"+extra)),extra
assert "gv_notice" not in groups(source + "void Reopen(){TriggerExecute(gt_show,true,false);}")
assert "gv_notice" not in groups(source.replace("if(selected==gv_options)", "if(Unknown(selected))"))
print("PASS adjacent windows, cursor barrier, disjoint waits, alias and trigger rejection")

# A detached paint loop may outlive the window. Keep it on its own wait
# frame and only reconstruct the UI. No trigger dispatch in the builder.
def animated_window(script):
    script = "trigger gt_paint;\n" + script
    script = script.replace("void ShowInit(){", """
bool Paint(bool testConds,bool runActions){
    fixed delay;
    delay=0.25;
    if(!runActions){return true;}
    while(true){
        libNtve_gf_SetDialogItemImage(gv_icon,"a",PlayerGroupAll());
        Wait(delay,c_timeGame);
    }
    return true;
}
void ShowInit(){gt_paint=TriggerCreate("Paint");""")
    return script.replace("DialogCreate(200", "TriggerExecute(gt_paint,true,false);\n    DialogCreate(200")


animated=animated_window(source)
assert groups(animated).get("gv_notice")==["Show","gt_show",["gv_icon"]]
result={}
project_families(animated, conditional=result, include_names={"Paint"})
assert "gv_notice" not in result
for old, new in [
    ('"Paint"', '"Unbound"'),
    ("gt_paint,true,false", "gt_paint,true,true"),
    ("Wait(delay", "Escape(DialogControlLastCreated()); Wait(delay"),
    ("Wait(delay", "Read(DialogLastCreated()); Wait(delay"),
    ("Wait(delay", "DialogCreate(40,40,0,0,0,false); Wait(delay"),
    ("Wait(delay", "Opaque(); Wait(delay"),
    ("Wait(delay", "gt_paint=null; Wait(delay"),
    ("Wait(delay", "gv_icon=0; Wait(delay"),
    ("gv_icon,\"a\"", "gv_options,\"a\""),
    ('gt_show=TriggerCreate', 'gt_paint=TriggerCreate("Paint");gt_show=TriggerCreate'),
]:
    assert old in animated and "gv_notice" not in groups(animated.replace(old,new)),new

adapter,report=generate(animated, ("gv_notice","gv_other"), ("gv_icon","gv_options"), expanded=True)
assert "ConditionalWindow50\tDialog\tgv_notice" in report
assert "TriggerExecute(gt_paint," not in adapter
stream=list(tokens(adapter))
verify(stream,pairs(stream),report.splitlines())
print("PASS asynchronous paint dispatch, imported and unknown callbacks, cursor escapes and duplicate factories")

# Player visibility is part of the window, not a second control factory.
seat = source.replace("if(!runActions)", "int seat; if(!runActions)", 1)
seat = seat.replace("DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);",
                    "seat=1;for(;seat<=8;seat+=1){DialogSetVisible(DialogLastCreated(),PlayerGroupSingle(seat),true);}")
assert groups(seat)["gv_notice"] == ["Show", "gt_show", ["gv_icon"]]
adapter, report=generate(seat, ("gv_notice","gv_other"), ("gv_icon","gv_options"), expanded=True)
assert "Supported\tDialog\tgv_notice\tConditional startup dialog." in report
stream=list(tokens(adapter))
verify(stream,pairs(stream),report.splitlines())
for old,new in (
    ("seat<=8","seat<=0"),
    ("seat<=8","seat<=17"),
    ("seat+=1","seat+=2"),
    ("PlayerGroupSingle(seat)","PlayerGroupSingle(2)"),
    ("DialogLastCreated(),PlayerGroupSingle(seat)","gv_other,PlayerGroupSingle(seat)"),
    ("seat=1;for","seat=1;Wait(0,c_timeGame);for"),
    ("Single(seat),true);}", "Single(seat),true);DoSomething();}"),
):
    assert old in seat
    assert "gv_notice" not in groups(seat.replace(old,new)),new
print("PASS bounded seat visibility preserves both GUI cursors and rejects unsafe loop variants")
