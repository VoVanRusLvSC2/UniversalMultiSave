"""Only reconstruct proven UI factories from an editable include."""
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate

root=ET.fromstring("<TriggerData/>")
source="""
struct Hud {
    int[4] lv_box;
    int[4] lv_picture;
};
Hud gv_hud;
void Attach(int p) {
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    gv_hud.lv_box[p]=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[p],30,15,c_anchorTopLeft,0,0,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_hud.lv_picture[p]=DialogControlLastCreated();

}
void Drop(int p) {
    DialogDestroy(gv_hud.lv_box[p]);
}
"""
def prepare(text, main=""):
    return scan_scripts(root,main,{"hud":text})

from ums_scenario.verification.registered_controls import verify, _families
from ums_scenario.parser.lexer import tokens, pairs

state=prepare(source)
code, report=generate("",[],[],expanded=True,scripts=state)
assert "RegisteredControl49" in report and "Supported\tControl\tgv_hud.lv_picture[i0]" in report
assert not index(code)["errors"]
def check(script, evidence):
    stream=list(tokens(script))
    verify(stream,pairs(stream),evidence.splitlines())
check(code,report)
assert "RegisteredWindow49\tDialog\tgv_hud.lv_box[i0]" in report
assert "RegisteredWindow49" not in generate("",[],[],expanded=True,scripts=prepare(
    source+"void LeakWindow(){Escape(gv_hud.lv_box[0]);}"))[1]
for old in ("UMSF49_WindowSurface(k,0,true)", "UMSF49_WindowSurface(k,gv_hud.lv_box",
            "UMSF49_Registered(k,0,0,", "UMSF49_Registered(k,gv_hud.lv_picture"):
    try:
        check(code.replace(old,"Bad"+old),report)
    except ValueError:
        continue
    raise AssertionError(old)
for program in (source+"void Leak(){Escape(gv_hud.lv_picture[0]);}",
                source+"void Colorize(){libNtve_gf_SetDialogItemStyle(gv_hud.lv_picture[1],\"X\",PlayerGroupAll());}"):
    assert "RegisteredControl49" not in generate("",[],[],expanded=True,scripts=prepare(program))[1]
evidence=["VacantSlot48\tControl\tbox[i0]\ti0!=1 && i0!=3"]
assert not _families(evidence,{"box[1]","box[2]"})
assert _families(evidence,{"box[1]","box[3]"})=={"box[i0]"}
print("PASS include control factories, escaped references, registered guards and sparse cells")

for init in ("InitGlobals", "umsSourceInitGlobals", "LaterReset"):
    added = "void "+init+"(){gv_hud.lv_box[0]=c_invalidDialogId;}"
    program, evidence = generate("",[],[],expanded=True,scripts=prepare(source+added))
    assert ("RegisteredWindow49" in evidence) == (init != "LaterReset"), init
    check(program, evidence)
print("PASS editor initializer renaming and rejection of later window reset")
