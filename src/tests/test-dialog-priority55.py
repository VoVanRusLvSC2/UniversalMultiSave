"""Only replay constant all-player priorities on the current control."""
import json
from ums_scenario.frontend.recovery_ast import _parser_input, _worker_parser

vm, _ = _worker_parser()
source = """
int panel;
int grid;
void Build() {
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    DialogSetRenderPriority(DialogLastCreated(),10);
    panel=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),100,20,c_anchorCenter,0,0,StringToText(""),"frame.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    grid=DialogControlLastCreated();
    libNtve_gf_SetDialogItemRenderPriority(DialogControlLastCreated(),-20,PlayerGroupAll());
}
"""

def recipe(script):
    result = json.loads(vm.get("umsDialogBuilders")(
        _parser_input(script), True, "[]", False, "[]", False, False, "[]"))
    return result.get("dialogs", {}).get("panel", "")

priority = "libNtve_gf_SetDialogItemRenderPriority"
body = recipe(source)
assert body.index("DialogSetRenderPriority") < body.index("panel=")
assert body.index("grid=") < body.index(priority)
for bad in (
    source.replace("-20", "Foreign()"),
    source.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
    source.replace("DialogControlLastCreated(),-20", "panel,-20"),
    source.replace("grid=DialogControlLastCreated();", "grid=DialogControlLastCreated();Wait(1,c_timeGame);"),
):
    assert priority not in recipe(bad)
print("PASS window priority before binding and literal child priority after publication")
