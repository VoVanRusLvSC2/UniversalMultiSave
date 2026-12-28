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
