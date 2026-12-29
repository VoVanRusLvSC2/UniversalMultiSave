"""Verify grid origins independently of the current numeric handle."""
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.widget_fades import verify_widget_fades
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.compiler.startup_grids import discover
source = """int[3] libUI_gv_cells;
trigger start;
bool Build(bool cond,bool act) {
    DialogControlCreate(3, c_triggerControlTypeImage);
    libUI_gv_cells[1]=DialogControlLastCreated();
    DialogControlSetVisible(libUI_gv_cells[1],PlayerGroupAll(),false);
    return true;
}
void Setup(){
    start=TriggerCreate("Build");
    TriggerAddEventMapInit(start);
}"""
path="libUI_gv_cells[i0]"
state=ScriptState()
state.rows=[(path,"Control",[("i0","3")])]
code,report=generate(source,[],[],scripts=state,expanded=True,index_controls=True)

assert "StartupGrid50\tControl\t"+path+"\tc_triggerControlTypeImage" in report
for bad in (source+"void Leak(){Escape(libUI_gv_cells[2]);}",
            source+"void Repeat(){TriggerExecute(start,true,true);}",
            source.replace("DialogControlLastCreated()","0"),
            source.replace("TriggerAddEventMapInit(start);",""),
            source.replace("DialogControlSetVisible","UnknownWrite"),
            source.replace("DialogControlCreate(3","DialogControlCreateFromTemplate(3")):
    assert not discover(bad,{path},set()),bad
assert not discover(source,{path},{"libUI_gv_cells"})
assert not discover(source,{path},{"Build"})


def verify(text):
    stream = list(tokens(text))
    return verify_widget_fades(stream,pairs(stream),report.splitlines())


assert verify(code)==1
for match in ("UMS_LoadInt(key+\"GridSlot50\")", *(
        f"UMSF50_GridCell(k,{path},c_triggerControlTypeImage,{i})" for i in range(3))):
    try:
        verify(code.replace(match,"false"))
    except ValueError as exc:
        assert "grid" in str(exc), exc
    else:
        raise AssertionError("missed startup grid corruption "+match)
print("PASS startup grid AST ownership, missing checks, helper tampering and external users")

from ums_scenario.compiler.displaced import Handoffs

# Astral characters occupy two UTF-16 code units in the SDK parser.
nested = "// 🌌\nint window; int[3] libUI_gv_panels;\n"+source.replace(
    "DialogControlCreate(3, c_triggerControlTypeImage);",
    """DialogControlCreate(window, c_triggerControlTypePanel);
    libUI_gv_panels[2]=DialogControlLastCreated();
    DialogControlCreateInPanel(libUI_gv_panels[2], c_triggerControlTypeImage);""")
state.rows.append(("libUI_gv_panels[i0]","Control",[("i0","3")]))
hands = Handoffs(nested)
code,report = generate(nested,[],[],scripts=state,expanded=True,index_controls=True,handoffs=hands)
packed = hands.apply()+code
assert report.count("GridPublication50")==2 and verify(packed)==2
for changed in (packed.replace("DialogControlLastCreated()", "DialogControl LastCreated()", 1),
                packed.replace("DataTableValueExists(true,\"UMS.fadeEnd.\"", "DataTableValue Exists(true,\"UMS.fadeEnd.\"", 1),
                packed.replace("libUI_gv_panels[2], c_trigger", "libUI_gv_panels[1], c_trigger"),
                packed.replace("bool Build(", "bool Other("),
                packed.replace("IntToString(1)", "IntToString(0)",1),
                packed.replace('address+"C",id','address+"C",0')):
    assert packed!=changed
    try:
        verify(changed)
    except ValueError as exc:
        assert "grid" in str(exc), exc
    else:
        raise AssertionError("accepted altered grid publication")
for altered in (nested.replace("libUI_gv_panels[2],", "libUI_gv_panels[1],"),
                nested.replace("cells[1]=", "cells[Next()]=")):
    hands = Handoffs(altered)
    _,report = generate(nested,[],[],scripts=state,expanded=True,index_controls=True,handoffs=hands)
    assert "GridPublication50\t"+path not in report
    assert hands.apply().count("Next()")==altered.count("Next()")
print("PASS grid history owner, scope, mixed indices and UTF-16 offsets")

# The exact parent slot must have a previous publication, even if the
# authored and executable scripts agree on the wrong index.
wrong = nested.replace("libUI_gv_panels[2],", "libUI_gv_panels[1],")
orphan = Handoffs(wrong)
_, bad_report = generate(wrong, [], [], scripts=state, expanded=True, index_controls=True, handoffs=orphan)
assert "GridPublication50\t" + path not in bad_report
assert "GridPublication50\tlibUI_gv_panels[i0]" in bad_report

# Setters can still address the implicit cursor across a direct field write.
def observed(middle):
    script = source.replace("    return true;", middle+"""
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),1,2,3);
    return true;""")
    return discover(script,{path},set())[path][2]


assert "DialogControlSetPosition" in observed("")
for boundary in ("Other();","DialogControlCreate(3,c_triggerControlTypeButton);",
                 "if (act) { Other(); }",
                 "DialogControlSetSize(libUI_gv_cells[1],PlayerGroupAll(),SideEffect(),10);"):
    assert "DialogControlSetPosition" not in observed(boundary)
print("PASS grid cursor effects stop at control flow, constructors and opaque calls")
