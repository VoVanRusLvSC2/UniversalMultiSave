"""Direct constructor results retain identity without replaying argument expressions."""
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.frontend.recovery_ast import index, verify_worker

source = """
// 🚀 non-BMP before all constructor spans
int gv_window;
int gv_panel;
int gv_item;
int gv_child;
int gv_mixed;
void Build() {
    gv_window = DialogCreate(1,2,3,Offset(),5,false);
    gv_panel = DialogControlCreate(gv_window,1);
    gv_item = DialogControlCreateFromTemplate(gv_window,2,"Label");
    gv_child = DialogControlCreateInPanel(gv_panel,3);
    gv_mixed = DialogControlCreateInPanelFromTemplate(gv_panel,4,"Button");
    gv_mixed = Foreign();
}
void Drop() { DialogDestroy(gv_window); }
"""
files = {"menu": source}
state = scan_scripts(ET.fromstring("<TriggerData/>"), "", files)
assert state.observed_widgets == {
    "gv_window": "Dialog", "gv_panel": "Control", "gv_item": "Control", "gv_child": "Control"
}, state.observed_widgets
assert not state.scalar_widgets and not state.widget_recipes
out = files["menu"]
verify_worker(out)
assert out.count("Offset()") == 1
for _, name in index(source)["widgets"]["constructors"]:
    assert out.count("= UMSL47_" + name + "(") == 1
for bad in (source.replace("Offset(),5", "Offset()"),
            "int DialogCreate(int a,int b,int c,int d,int e,bool f){return 1;}"+source):
    assert not any(name=="DialogCreate" for _,name in index(bad)["widgets"]["constructors"])
print("PASS direct UI results, nested panels, templates, mixed writers and SDK shadowing")
