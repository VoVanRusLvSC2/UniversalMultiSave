from ums_scenario.fields import generate
from ums_scenario.presentation import observed_calls
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.verification.live_owners import verify_live_owners
from ums_scenario.parser.lexer import tokens, pairs

source = """trigger gt_Init;
int gv_window;
int[4] gv_images;
bool Boot(bool testIt,bool runIt){
    if (!runIt) {return true;}
    DialogCreate(480,240,c_anchorTop,30,40,false);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),false);
    DialogSetImageVisible(DialogLastCreated(),false);
    gv_window=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),200,30,c_anchorLeft,10,0,StringExternal("Param/Value/ABC"),"first.dds",c_triggerImageTypeNormal,false,Color(100.0,100.0,100.0),c_triggerBlendModeNormal);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    gv_images[1]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),300,40,c_anchorLeft,10,0,StringExternal("Param/Value/XYZ"),"second.dds",c_triggerImageTypeNormal,false,Color(100.0,100.0,100.0),c_triggerBlendModeNormal);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
    gv_images[3]=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,30,c_anchorCenter,0,0,StringExternal("Param/Value/TITLE"),ColorWithAlpha(0,0,0,0),false,2.0);
    return true;
}
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitTrigger();}
"""
code,report=generate(source,(),(),expanded=True)
code = observed_calls(code)


def verify(script, inventory):
    stream = list(tokens(script))
    verify_live_owners(stream, pairs(stream), inventory.splitlines())


claim = next(l for l in report.splitlines() if l.startswith("FixedProjection50\t"))
assert "FixedBuilder50\tDialog\tgv_window\tgv_images[i0]" in report
verify(code, report)
for script, inventory in (
    (code.replace("UMSX_libNtve_gf_CreateDialogItemLabel(", "libNtve_gf_CreateDialogItemLabel("), report),
    (code.replace("TITLE", "OTHER"), report),
    (code.replace("first.dds","second.dds"), report),
    (code.replace("gv_images[3]", "gv_images[1]"), report),
    (code, report.replace(claim, "")),
    (code, report.replace(claim, claim+"\n"+claim)),
    (code, report.replace("gv_window\t1,3", "gv_window\t1,2")),
):
    assert (script, inventory)!=(code, report)
    try:
        verify(script, inventory)
    except ValueError:
        continue
    raise AssertionError("Corrupt projected window accepted")

for old, new in (
    ("gv_images[3]", "gv_images[1]"),
    ("gv_images[3]", "gv_images[gv_window]"),
    ("return true;\n}", "Other(DialogControlLastCreated()); return true;\n}"),
    ('StringExternal("Param/Value/TITLE")', "CustomTitle()"),
):
    changed=source.replace(old,new)
    assert source!=changed and not index(changed)["widgets"]["projectedRosters"]
print("PASS projected arrays, checked decorations, cursor escapes and damaged recipes")
