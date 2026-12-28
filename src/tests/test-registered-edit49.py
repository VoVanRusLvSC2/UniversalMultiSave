from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
import xml.etree.ElementTree as ET
src="""int gv_win;
int gv_edit;
void Show(){
    DialogCreate(400,200,c_anchorTopLeft,0,0,true);
    gv_win=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeEditBox);
    gv_edit=DialogControlLastCreated();
    libNtve_gf_SetDialogItemEditorValue(DialogControlLastCreated(),"",PlayerGroupAll());
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),400,53);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTopLeft,30,320);
    return;
}
"""
def compile_edit(s):
 state=scan_scripts(ET.fromstring("<TriggerData/>"),"",{"ui":s})
 return generate("",[],[],expanded=True,scripts=state)

from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.registered_controls import verify
src+="void Drop(){DialogDestroy(gv_win);}"
code,report=compile_edit(src)
assert "RegisteredControl49\tControl\tgv_edit" in report
assert "Supported\tControl\tgv_edit" in report
stream=list(tokens(code))
verify(stream,pairs(stream),report.splitlines())
for old,new in (("PlayerGroupAll()", "PlayerGroupSingle(2)"),
                ("return;","Forward(gv_edit);"),
                ("return;","Forward(DialogControlLastCreated());"),
                ("c_triggerControlTypeEditBox","c_triggerControlTypeListBox")):
    assert "RegisteredControl49\tControl\tgv_edit" not in compile_edit(src.replace(old,new))[1],new
print("PASS registered edit, typed constructor and all-seat baseline, rejected alias and cursor escape")

from ums_scenario.analysis.registered_effects import isolated_effects
from ums_scenario.frontend.recovery_ast import index

pointer=src.replace("    return;", """
    DialogCreate(300,200,c_anchorTopLeft,0,0,false);
    DialogSetRenderPriority(DialogLastCreated(),1);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
    return;""")+"""
trigger gt_Hover;
bool Hover(bool test,bool run){
    if(gv_edit==EventDialogControl()){
        libNtve_gf_SetDialogItemEditorValue(gv_edit,"",PlayerGroupSingle(EventPlayer()));
    }
    return true;
}
void Init(){
    gt_Hover=TriggerCreate("Hover");
    TriggerAddEventDialogControl(gt_Hover,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeMouseEnter);
}
"""
clicks={}
effects=isolated_effects(index(pointer)["widgets"],[],clicks)
assert "gv_edit" in effects and "gv_edit" in clicks
assert clicks["gv_edit"].resolve("gv_edit",{"gt_Hover":"Hover"})[0].endswith("MouseEnter\tReverse")
for bad in (pointer.replace("DialogLastCreated(),1);","DialogControlLastCreated(),1);"),
            pointer.replace("MouseEnter","Unknown")):
    proof={}
    effects=isolated_effects(index(bad)["widgets"],[],proof)
    assert "gv_edit" not in effects or not proof["gv_edit"].resolve("gv_edit",{"gt_Hover":"Hover"})
print("PASS named edit pointer requires a verified event and cursor-independent priority")

# A helper that waits may resume without ever borrowing the cursor.
# Only the registered codec captures the actual per-seat edit text.
delayed = "trigger gt_open; void Pause(){ Wait(0.25,c_timeGame); }\n" + src.replace(
    "void Show()", "bool Show(bool test,bool run)").replace("return;", "Pause(); return true;") + """
void Start(){gt_open=TriggerCreate("Show");TriggerAddEventMapInit(gt_open);}
"""
widgets=index(delayed)["widgets"]
[(site, kind, axes, origin), symbols], = widgets["dispatchControls"]
assert widgets["widgetOwners"][site][0] == "gv_edit" and not axes
assert kind == "c_triggerControlTypeEditBox" and origin > 0 and "Pause" in symbols
assert "gv_edit" in isolated_effects(widgets,[])
assert "gv_edit" not in isolated_effects(widgets,["void Pause();"])
assert not widgets["rawControls"]
code, report = compile_edit(delayed)
assert "Supported\tControl\tgv_edit" in report, report[:500]
stream=list(tokens(code))
verify(stream,pairs(stream),report.splitlines())
for action in ("Forward(DialogControlLastCreated());", "Forward(gv_edit);", "Opaque();"):
    bad = delayed.replace("Wait(0.25,c_timeGame);", "Wait(0.25,c_timeGame);" + action)
    assert "gv_edit" not in isolated_effects(index(bad)["widgets"],[]), action
for mutation in (delayed.replace("PlayerGroupAll()", "PlayerGroupSingle(2)"),
                 delayed.replace('gt_open=TriggerCreate("Show");', ''),
                 delayed.replace("Pause();", "Pause(); Forward(DialogControlLastCreated());")):
    assert "Supported\tControl\tgv_edit" not in compile_edit(mutation)[1]
print("PASS suspended editor handoff, external dependencies and value baseline")

# Text tags have their own cursor. Check nested arguments, receiver identity
# and the resumed suffix independently from the SDK arity table.
floating = delayed.replace("Pause();", """
    Pause();
    TextTagSetTime(TextTagLastCreated(),1,2.0);
    TextTagDestroy(TextTagLastCreated());
    CinematicFade(false,1.0,0,Color(0,0,0),0.0,false);
""")
facts = index(floating)["widgets"]
assert "gv_edit" in isolated_effects(facts, [])
assert "gv_edit" not in isolated_effects(facts, ["void TextTagDestroy(int id);"])
for bad in (floating.replace("TextTagLastCreated()", "DialogControlLastCreated()"),
            floating.replace("1,2.0", "1,2.0,3.0"),
            floating.replace("Pause();", "Pause(); TextTagUnknown(0);"),
            floating.replace("return true;", "Forward(DialogControlLastCreated()); return true;"),
            floating + "void TextTagDestroy(int id){Forward(DialogControlLastCreated());}"):
    assert "gv_edit" not in isolated_effects(index(bad)["widgets"], [])
print("PASS independent floating text cursor, nested reads and shadowed natives")
