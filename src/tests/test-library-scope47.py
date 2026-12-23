"""External TriggerLib declarations must respect the GUI variable owner."""
from pathlib import Path
from tempfile import TemporaryDirectory

from ums_scenario.analysis.external_state import variable_types


def variable(uid, kind):
    return (f'<Element Type="Variable" Id="{uid}"><Identifier>Slot</Identifier>'
            f'<VariableType><Type Value="{kind}"/></VariableType></Element>')


with TemporaryDirectory() as work:
    root = Path(work)
    def bindings(content):
        (root / "Triggers").write_text(
            '<TriggerData><Library Id="Test">'+content+'</Library></TriggerData>', encoding="utf-8")
        return variable_types(root, "Test")

    for owner in ("FunctionDef", "Trigger", "Structure"):
        scoped = (f'<Element Type="{owner}" Id="A"><Variable Type="Variable" Id="B"/></Element>'
                  + variable("B", "int"))
        assert "slot" not in bindings(scoped)
        assert bindings(scoped + variable("C","control"))["slot"] == "control"
        assert bindings(scoped + variable("C","control") + variable("D","int"))["slot"] is None
print("PASS external global type excludes function locals, trigger locals and record members")

from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.external_widgets import persistent_widgets

library = """
int libA_gv_dialog;
int[2] libA_gv_buttons;
void Start(){
    DialogCreate(1,1,1,1,1,false);
    libA_gv_dialog = DialogLastCreated();
    DialogControlCreate(libA_gv_dialog,c_triggerControlTypeButton);
    libA_gv_buttons[1] = DialogControlLastCreated();
}
"""
def bound(extra="", consumer=""):
    return persistent_widgets(index(library+extra),index("void Reset(){"+consumer+"}"))

expected={"libA_gv_dialog":"Dialog","libA_gv_buttons[]":"Control"}
assert bound()==expected, bound()
assert bound(consumer="DialogDestroyAll();")==expected
assert not bound("void End(){ DialogDestroy(libA_gv_dialog); }")
assert not bound("void End(){ DialogDestroyAll(); }")
assert not bound("void End(){ DialogDestroy(GetUnknown()); }")
assert not bound(consumer="DialogControlDestroy(libA_gv_buttons[1]);")
assert "libA_gv_buttons[]" not in bound(consumer="libA_gv_buttons[0] = 33;")
print("PASS external UI matches constructor and excludes stale bindings, alias destruction and foreign writes")

from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate

state = ScriptState(external_widgets=expected)
state.rows=[("libA_gv_dialog","int",[]),("libA_gv_buttons[i]","int",[("i",2)])]
state.roots={"libA_gv_dialog","libA_gv_buttons"}
code,report=generate("void Test(){}",[],[],expanded=True,scripts=state)
assert not index(code)["errors"]
for name,control in [("libA_gv_dialog","false"),("libA_gv_buttons[i]","true")]:
    for save in ("true", "false"):
        assert code.count(f"UMSL47_ExternalWidget(k,{name},{control},{save});")==1
print("PASS external UI is captured and prepared once, never replayed during refresh")

import xml.etree.ElementTree as ET
from ums_scenario.analysis.actions import route_libraries

root = ET.fromstring("<TriggerData/>")
init = """void InitGlobals() {
    // DialogControlHookupStandard(0,x)
    gv_screen = DialogControlHookupStandard(c_triggerControlTypePanel, ResolvePath());
}
"""
patched = route_libraries(root, init)
assert patched == init.replace("= DialogControl", "= UMSX_DialogControl")
assert route_libraries(root,patched) == patched
print("PASS global initializer observes a layout binding exactly once, preserving argument evaluation")
