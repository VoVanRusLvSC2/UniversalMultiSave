"""An image allocation changes the child cursor but preserves the window."""
import json
from ums_scenario.frontend.recovery_ast import _parser_input, _worker_parser

vm, _ = _worker_parser()
source = """
int gv_win;
int gv_pic;
int gv_icon;
void InitGlobals() {
    gv_win=c_invalidDialogId;
    gv_pic=c_invalidDialogControlId;
    gv_icon=c_invalidDialogControlId;
}
void Open() {
    Wait(0.1,c_timeGame);
    DialogCreate(200,100,c_anchorCenter,0,0,true);
    DialogSetFullscreen(DialogLastCreated(),true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),2,3,c_anchorTop,0,0,StringToText(""),"a.tga",c_triggerImageTypeNormal,true,Color(10,20,30),c_triggerBlendModeNormal);
    gv_pic=DialogControlLastCreated();
    DialogControlSetFullDialog(DialogControlLastCreated(),PlayerGroupAll(),true);
    gv_win=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),50,50);
    libNtve_gf_SetDialogItemImage(DialogControlLastCreated(),"icon.tga",PlayerGroupAll());
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorCenter,0,0);
    gv_icon=DialogControlLastCreated();
}
"""


def builders(script):
    return json.loads(vm.get("umsDialogBuilders")(
        _parser_input(script), True, "[]", False, "[]", False, False, "[]"))


facts = builders(source)
body = facts["dialogs"]["gv_win"]
assert body.index("gv_pic=") < body.index("gv_win=") < body.index("gv_icon=")
for child in ("gv_pic", "gv_icon"):
    assert facts["children"][child][0] == "gv_win"
for bad in (
    source.replace("gv_win=Dialog", "Wait(0,c_timeGame);gv_win=Dialog"),
    source.replace("gv_win=Dialog", "Other();gv_win=Dialog"),
    source.replace("gv_pic=Dialog", "if(ok){Other();}gv_pic=Dialog"),
    source.replace("gv_pic=DialogControlLastCreated();", ""),
    source.replace("Image(DialogLastCreated(),2", "Image(other,2"),
    source.replace('"a.tga"', "ImageFile()"),
    source.replace("gv_pic=Dialog", "int gv_pic;gv_pic=Dialog"),
    source.replace("gv_win=DialogLastCreated();", ""),
):
    assert "gv_win" not in builders(bad).get("dialogs", {}), bad
print("PASS a named image preserves the window cursor only within one uninterrupted constructor")
