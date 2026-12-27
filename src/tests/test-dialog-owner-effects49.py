from ums_scenario.frontend.recovery_ast import index
source="""int gv_dialog;
int gv_item;
int gv_old;
void Init(){
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    gv_dialog=DialogLastCreated();
    if (gv_old>0) { DialogControlDestroy(gv_old); }
    PortraitSetRenderType(PortraitGetTriggerControl(DialogControlLastCreated()),0);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_item=DialogControlLastCreated();
}
"""
def window(text):
    w=index(text)["widgets"]
    return {f:owner for f,role,owner in w["widgetOwners"]}
from ums_scenario.catalog.dialog_effects import owner_arities

def check(text):
    owners=window(text)
    assert owners["gv_dialog"].startswith("#") and owners["gv_item"]==owners["gv_dialog"],owners

check(source)
portrait=source.replace("    PortraitSetRenderType", """
    PortraitSetBorderVisible(PortraitLastCreated(),false);
    PortraitSetModel(PortraitLastCreated(),"model",false);
    if (PlayerType(1)==PlayerStatus(2)) {
        DialogSetTitle(gv_dialog,TextWithColor(PlayerName(1),Color(100,100,100)));
    }
    PortraitSetRenderType""")
check(portrait)
assert window(portrait.replace("PlayerName(1)","PlayerName(Other())"))["gv_item"]=="?"
loop=source.replace("    DialogControlCreate(", "    while (gv_old>0) { DialogControlCreate(").replace(
    "gv_item=DialogControlLastCreated();","gv_item=DialogControlLastCreated(); DialogControlDestroy(gv_old); }")
check(loop)
for bad in (
    source.replace("DialogControlDestroy","DialogDestroy"),
    source.replace("DialogControlDestroy(gv_old)","DialogControlDestroy(Other())"),
    source.replace("PortraitGetTriggerControl(DialogControlLastCreated())","PortraitGetTriggerControl(Other())"),
    source.replace("PortraitGetTriggerControl(DialogControlLastCreated())","PortraitGetTriggerControl(gv_old,0)"),
    source.replace("DialogControlDestroy(gv_old);","DialogControlDestroy(gv_old); Wait(0.0,c_timeGame);"),
    loop.replace("DialogControlDestroy(gv_old); }","DialogCreate(80,40,c_anchorCenter,0,0,true); }"),
    "void DialogControlDestroy(int id){DialogCreate(80,40,c_anchorCenter,0,0,true);}\n"+source,
):
    assert window(bad).get("gv_item","?")=="?",bad
assert not owner_arities({"PortraitGetTriggerControl":["void","int"],"DialogControlDestroy":["void","unit"]})
print("PASS parent cursor across portrait reads and child retirement, reject branch, loop and nested cursor mutations")

late = """
int[3] gv_windows;
int gv_caption;
void Init(){
    DialogCreate(480,240,c_anchorCenter,0,0,true);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypePortrait);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),FixedToInt(100.0),100);
    PortraitSetModel(PortraitGetTriggerControl(DialogControlLastCreated()),"model",false);
    PortraitSetBorderVisible(PortraitLastCreated(),false);
    PortraitSetRenderType(PortraitLastCreated(),0);
    gv_windows[1]=DialogLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),90,30,c_anchorCenter,0,0,StringExternal("T"),Color(100,100,100),false,2.0);
    gv_caption=DialogControlLastCreated();
}
"""
from ums_scenario.fields import generate
def projected(s):
    return "WindowEdge49\tControl\tgv_caption\tgv_windows[i0]\tgv_windows[1]" in generate(s,(),(),expanded=True)[1]

assert projected(late),generate(late,(),(),expanded=True)[1]
for bad in (late.replace('"model",false','"model",true'),
            late.replace('"model",false','"model",Condition()'),
            late.replace('FixedToInt(100.0)','FixedToInt(Other())'),
            late.replace('gv_windows[1]=','Wait(1.0,c_timeGame); gv_windows[1]='),
            'int PortraitLastCreated(){return 2;}'+late):
    assert not projected(bad)
assert window(portrait.replace('"model",false','"model",true'))["gv_item"]=="?"
print("PASS delayed publication across synchronous portrait configuration and checked slot projection")
