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

# Rotation can first appear after the snapshot. Only the standard image
# factory has both a reset path and a post-load journal check.
spin = "void Spin(){libNtve_gf_SetDialogItemRotation(gv_hud.lv_picture[1],90,PlayerGroupAll());}"
for extra, eligible in (("",True),("void Leak(){Escape(gv_hud.lv_picture[0]);}",False)):
    program,evidence=generate("",[],[],expanded=True,scripts=prepare(source+spin+extra))
    assert ("RegisteredControl49" in evidence)==eligible
    if eligible:
        assert "stale rotation" in program
        check(program,evidence)
print("PASS late rotation for registered stock images only")

# Two images can receive explicit priorities after both assignments.
maker=next(x for x in source.splitlines() if "CreateDialogItemImage" in x)
pair="int gv_first; int gv_second; int gv_host; void Build(){DialogCreate(65,30,c_anchorCenter,0,0,true);gv_host=DialogLastCreated();"+maker.replace("gv_hud.lv_box[p]", "gv_host")+"gv_first=DialogControlLastCreated();"+maker.replace("gv_hud.lv_box[p]", "gv_host").replace(",0,0,",",-2,0,")+"""
gv_second=DialogControlLastCreated();
libNtve_gf_SetDialogItemRenderPriority(gv_second,10,PlayerGroupAll());
libNtve_gf_SetDialogItemRenderPriority(gv_first,11,PlayerGroupAll());
}
"""
priority="libNtve_gf_SetDialogItemRenderPriority"
for script,expected in [(pair,True),(pair.replace("gv_second,10","gv_first,10").replace("gv_second=Dialog","gv_first=Dialog"),False),
                       (pair.replace("11,PlayerGroupAll()","11,PlayerGroupSingle(2)"),False),
                       (pair.replace("-2,0","Unknown(),0"),False),
                       (pair.replace("gv_second=Dialog","Wait(1.0,0);gv_second=Dialog"),False)]:
    rows=index(script)["widgets"]["controlEffects"]
    found=any(r[0]=="gv_first" and priority in r[-1] for r in rows)
    assert found==expected,(rows,script)
print("PASS grouped priority, reassignment, per-seat, unknown call and yield boundaries")

# A local loop bound can separate a stock image from a later cursor read.
def loop_image(bound, separate=True):
    scalar = source.replace("[4]", "").replace("[p]", "")
    scalar = scalar.replace("void Attach(int p) {", """void Attach(int p) {
    const int limit = BOUND;
    int i;
    int other;""".replace("BOUND", str(bound)))
    script = scalar.replace("gv_hud.lv_picture=DialogControlLastCreated();", """
    gv_hud.lv_picture=DialogControlLastCreated();
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    other=DialogLastCreated();
    i=1;
    for(;i<=limit;i+=1){
        DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
        other=DialogControlLastCreated();
    }
    other=DialogControlLastCreated();""")
    if separate:
        return script
    return script.replace("    DialogCreate(65,30,c_anchorCenter,0,0,true);\n    other=DialogLastCreated();", "").replace(
        "DialogControlCreate(DialogLastCreated(),", "DialogControlCreate(gv_hud.lv_box,")


for bound in (0, 1, 5):
    program, evidence = generate("", [], [], expanded=True, scripts=prepare(loop_image(bound)))
    assert not index(program)["errors"]
    check(program, evidence)
    assert ("Supported\tControl\tgv_hud.lv_picture\t" in evidence) == (bound > 0), bound
print("PASS positive and zero-trip loop handoffs through registered code generation")

shared = loop_image(5, separate=False)
program, evidence = generate("", [], [], expanded=True, scripts=prepare(shared))
check(program, evidence)
assert "Partial\tControl\tgv_hud.lv_picture\tAST registered instances. No reconstruction route" in evidence

# Two independent publications of the same declaration require two real
# window checks. A surviving child alone cannot prove its parent's layout.
body = source.split("void Attach(int p) {")[1].split("}")[0]
cells = "".join(body.replace("[p]", f"[{i}]").replace(
    f"gv_hud.lv_box[{i}],30", "DialogLastCreated(),30") for i in (1, 3))
sparse = (source.split("void Attach")[0] + "void Make(){" + cells
          + "}void Drop(int p){DialogDestroy(gv_hud.lv_box[p]);}")
program, evidence = generate("", [], [], expanded=True, scripts=prepare(sparse))
assert "Supported\tDialog\tgv_hud.lv_box[i0]\tRegistered window surface." in evidence
assert evidence.count("RegisteredWindow49\tDialog\tgv_hud.lv_box[") == 2
check(program, evidence)
from ums_scenario.verification.vacant_slots import verify_vacant_slots
verify_vacant_slots(list(tokens(program)), evidence.splitlines())
for prefix in ("RegisteredWindow49\tDialog\tgv_hud.lv_box[3]", "VacantSlot48\tDialog"):
    incomplete = "\n".join(line for line in evidence.splitlines() if not line.startswith(prefix))
    try:
        check(program, incomplete)
    except ValueError:
        continue
    raise AssertionError(prefix)
for extra in ("void Leak(){Escape(gv_hud.lv_box[3]);}", "void Reset(){gv_hud.lv_box[0]=0;}"):
    _, incomplete = generate("", [], [], expanded=True, scripts=prepare(sparse + extra))
    assert "Supported\tDialog\tgv_hud.lv_box[i0]" not in incomplete
print("PASS sparse dialog array, absent slots, independent factories and per-cell verification")
