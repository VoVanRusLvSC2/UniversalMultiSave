"""Reject omitted, swapped or merely declared UI restore functions."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import dialog_callbacks, verify

callbacks=dialog_callbacks(["DialogLifetime\tDialog\tgv_panel", "ChildRebind\tControl\tgv_button"])
a,b=sorted(callbacks)
stub=f"void {a}() {{ Run(); }} void {b}() {{ Run(); }}"
prepare="void UMS_AutoPrepareFields() { "+a+"(); "+b+"(); }"
assert not verify(stub+prepare,callbacks)
for broken in (stub, stub+stub+prepare, stub+prepare.replace(a,b),
               stub.replace("Run();","")+prepare,stub+prepare.replace("Prepare","Save"),
               stub+prepare.replace(a+"();",f'Print("{a}();"); /* {a}(); */'),
               f"void {a}();void {b}();"+prepare):
    try:
        verify(broken,callbacks)
    except ValueError:
        continue
    raise AssertionError(broken)
print("PASS packed dialog callback inventory checks stable keys, definitions and prepare references")

from ums_scenario.compiler.frames import CONTROL_INDEX
refresh = """
void UMS_AutoRefresh() {
    UMSW_ResetButtons();
    UMS_RegisterControl(k,buttons[i]); UMSW_Track(k,buttons[i]);
    UMS_RegisterControl(k,0);
}
"""
from ums_scenario.presentation import index_table_names
verify(index_table_names(CONTROL_INDEX)+refresh)
stats = {}
verify(CONTROL_INDEX+refresh,inventory=stats)
assert stats["clickBindings"]==1
for bad in (refresh.replace("UMSW_ResetButtons();",""),
            refresh.replace("UMSW_Track(k,buttons[i]);","/* UMSW_Track(k,buttons[i]); */"),
            refresh.replace("UMSW_Track(k,buttons[i]);","UMSW_Track(k,buttons[j]);"),
            refresh.replace("UMS_RegisterControl(k,0);","UMSW_Track(k,0);")):
    try:
        verify(CONTROL_INDEX+bad)
    except ValueError:
        continue
    raise AssertionError("Invalid click index passed")
print("PASS click index rejects missing reset, swapped coordinates, phantom or extra bindings")

grid = "if (cells[i]>0) { UMSW_Track(k,cells[i]); }"
grid_code = CONTROL_INDEX+refresh.replace("UMS_RegisterControl(k,0);",grid)
grid_code += "void Save(){UMSL_Grid(k,cells[i],true);}"
verify(grid_code,inventory=stats)
assert stats["clickBindings"]==2
try:
    verify(grid_code.replace("UMSL_Grid(k,cells[i]", "UMSL_Grid(k,cells[j]"))
except ValueError:
    pass
else:
    raise AssertionError("Mismatched grid coordinates passed")

try:
    verify(grid_code.replace(grid,"")+"void UMSL_GridInput(){}")
except ValueError:
    pass
else:
    raise AssertionError("Missing grid binding passed")

from check_compiled import binding_key, verify_child_state, tokens, pairs

rows=["ChildRebind\tControl\tgv_button"]
key=binding_key("gv_button","Control")
program="""
void UMS_AutoSave() {
    k="@key";
    UMSX_Control(k,gv_button,true);
}
void UMS_AutoPrepareFields() {
    k="@key";
    if (active) { UMSX_Control(k,gv_button,false); }
    else { UMSX_Control(k,gv_button,false); }
}
""".replace("@key",key)

def validate(source):
    stream=list(tokens(source))
    verify_child_state(stream,pairs(stream),rows)

validate(program)
validate(program.replace("    k=", "    string umsLocal_k_; umsLocal_k_=").replace("(k,", "(umsLocal_k_,"))
for source in (program.replace(key,"wrong"),program.replace("true","false"),
               program.replace("gv_button","gv_other",1),
               program.replace("UMSX_Control(k,gv_button,false);","/* UMSX_Control(k,gv_button,false); */",1)):
    try:
        validate(source)
    except ValueError:
        continue
    raise AssertionError(source)
print("PASS child control save and both prepare branches require the correct field, key and direction")
