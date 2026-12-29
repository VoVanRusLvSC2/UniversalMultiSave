"""GUI retention is atomic across dialog and control actions."""
from xml.etree import ElementTree as ET

from scenario_bind import retain
from ums_scenario.frontend.recovery_ast import verify_worker

doc = """<TriggerData>
<Library Id="Z"><Element Type="Variable" Id="A"/></Library>
<Element Type="Trigger" Id="T"><Variable Type="Variable" Id="L"/></Element>
<Element Type="FunctionCall" Id="D"><FunctionDef Library="Ntve" Id="F4B5BEE7"/><Parameter Id="P"/></Element>
<Element Type="Param" Id="P"><ParameterDef Id="X"/><Variable Id="V"/></Element>
<Element Type="FunctionCall" Id="C"><FunctionDef Library="Ntve" Id="6BA3F195"/><Parameter Id="Q"/></Element>
<Element Type="Param" Id="Q"><ParameterDef Id="Y"/><FunctionCall Id="Movie"/></Element>
<Element Type="FunctionCall" Id="Movie"><FunctionDef Library="Ntve" Id="E6F8D690"/></Element>
<Element Type="FunctionCall" Id="Local"><FunctionDef Library="Ntve" Id="F4B5BEE7"/><Parameter Id="S"/></Element>
<Element Type="Param" Id="S"><ParameterDef Id="X"/><Variable Id="L"/></Element>
</TriggerData>"""
source = """// 📍
void libZ_Free(){DialogDestroy(gv_keep);}
void Apply(int lv_local){
    DialogDestroy(gv_items[Next()].menu);
    DialogDestroy(lv_local);
    DialogControlDestroy(CutsceneGetTriggerControl(gv_scene));
}
"""
root = ET.fromstring(doc)
original = ET.tostring(root)
try:
    retain(root, source.replace("CutsceneGetTriggerControl(gv_scene)", "gv_other"))
except ValueError as exc:
    assert "DialogControl" in str(exc), exc
else:
    raise AssertionError("Mismatched call family accepted")
assert ET.tostring(root) == original

startup = root.find("Element[@Type='Trigger']")
library = root.find("Library")
changed = retain(root, source)
assert startup is root.find("Element[@Type='Trigger']")
assert library is root.find("Library")
ET.SubElement(startup, "Action", Type="FunctionCall", Id="AfterRetention")
assert root.find("Element/Action[@Id='AfterRetention']") is not None
assert changed.count("Next()") == 1
assert "DialogDestroy(lv_local)" in changed
assert "DialogDestroy(gv_keep)" in changed
assert "UMSL47_HideDialogControl(CutsceneGetTriggerControl(gv_scene))" in changed
assert "UMSL47_HideDialog(gv_items[Next()].menu)" in changed
assert len(root.findall("Element/Value[.='false']")) == 2
assert len(root.findall("Element/FunctionDef[@Id='00000192']")) == 2
assert len(root.findall("Element/FunctionDef[@Id='F4B5BEE7']")) == 1
assert len(root.findall("Element/FunctionDef[@Id='72C1FB76']")) == 1
assert len(root.findall("Element/FunctionDef[@Id='E37ACA0E']")) == 1
verify_worker(changed)
print("PASS atomic GUI retention, local IDs, cutscene controls, library scope and single evaluation")


# The editor may leave comments next to an action or inside its definition.
with_comments = doc.replace("<Library", "<!-- author note --><Library").replace(
    '<Parameter Id="P"/>', '<!-- note in action --><Parameter Id="P"/>')
root = ET.fromstring(with_comments, parser=ET.XMLParser(target=ET.TreeBuilder(insert_comments=True)))
retain(root, source)
assert b"<!-- author note -->" in ET.tostring(root)
assert b"<!-- note in action -->" in ET.tostring(root)
assert len(root.findall("Element/Value[.='false']")) == 2
print("PASS comments do not shift retention targets or disappear from actions")


# Both substitutions can insert a helper at the same function boundary.
# Compare the single-tree path with separate, independently parsed passes.
from ums_scenario.compiler.retain import guard_retained

for script in (source, source.replace("void Apply", "void gt_Start_Func() {}\nvoid Apply")):
    first = guard_retained(script, "Dialog", 1, 1, libraries=["Z"])
    expected = guard_retained(first, "DialogControl", 1, cutscenes=1, libraries=["Z"])
    result = retain(ET.fromstring(doc), script)
    assert result == expected
    verify_worker(result)
print("PASS shared AST preserves both helper order and worker declaration boundaries")
