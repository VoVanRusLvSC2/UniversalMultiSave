"""Post-construction animation loops must not leak the implicit control handle."""
from ums_scenario.frontend.recovery_ast import index


def proven(tail, prefix=""):
    source = prefix + """
int[5] gv_icons;
int gv_window;
bool Build(){
    int i;
    libNtve_gf_CreateDialogItemImage(gv_window,80,40,c_anchorTopLeft,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_icons[4] = DialogControlLastCreated();
    i=1;
    for (;i<=4;i+=1) {
        DialogControlFadeTransparency(gv_icons[i],PlayerGroupAll(),0.0,100.0);
        libNtve_gf_SetDialogItemRotation(gv_icons[i],180,PlayerGroupAll());
    }
    """ + tail + """
    return true;
}
"""
    tree = index(source)
    assert not tree["errors"]
    w = tree["widgets"]
    return any(w["widgetOwners"][row[0]][0] == "gv_icons[]" for row in w["rawControls"])


wait = "Wait(0.3,c_timeGame);"
assert proven(wait)
assert not proven(wait+wait)
assert not proven("Wait(0.3,0);")
assert not proven(wait + "Other(DialogControlLastCreated());")
assert not proven("Wait(Other(),c_timeGame);")
assert not proven(wait, "void Wait(fixed t,int clock){Other(DialogControlLastCreated());}")
assert not proven("DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.1,0.0);")
print("PASS animation loop cursor isolation, waits, shadowing and hidden reads")
