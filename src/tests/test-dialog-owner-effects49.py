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
