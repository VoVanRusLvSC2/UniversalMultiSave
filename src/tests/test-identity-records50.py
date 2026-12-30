"""Bind only uniquely owned anonymous fields with a verified array shape."""
import xml.etree.ElementTree as ET
from ums_scenario.analysis.records import pin_fields

script = """
const int width = 4;
struct gs_Story { int[width + 1] lv_abcdefghijklmnop; };
gs_Story[2] gv_stories;
"""
xml = """<TriggerData>
<Element Type="Structure" Id="A"><Variable Type="Variable" Id="B"/></Element>
<Element Type="Variable" Id="B">
    <VariableType><Type Value="control"/><ArraySize Value="4"/></VariableType>
</Element>
</TriggerData>"""
reference = script.replace("width + 1", "5").replace("abcdefghijklmnop", "ponmlkjihgfedcba")
root = ET.fromstring(xml)
expected = {"gv_stories[i0].lv_abcdefghijklmnop[i1]": "B"}
assert pin_fields(root, script, reference) == expected
assert pin_fields(root, script, reference) == expected
assert len(root.findall("Element/Identifier")) == 1
for different in (reference.replace("[5]", "[6]"), reference.replace("[2]", "[3]")):
    root = ET.fromstring(xml)
    assert not pin_fields(root, script, different)
    assert root.find("Element/Identifier") is None
root = ET.fromstring(xml)
root.append(ET.fromstring(xml)[1])
assert not pin_fields(root, script)
assert not root.findall("Element/Identifier")
print("PASS constant array dimensions, repeated pinning and ambiguous variable IDs")

from ums_scenario.waits import expand_waits
for checked in (True, False):
    root = ET.fromstring(xml)
    assert not pin_fields(root, script, reference.replace("[5]", "[6]"))
    expand_waits(root, script, records_checked=checked)
    assert len(root.findall("Element/Identifier")) == int(not checked)
for changed in (xml.replace('Id="B"/>', 'Id="B" Library="Other"/>'),
                xml.replace('<VariableType>', '<Disabled/><VariableType>')):
    root = ET.fromstring(changed)
    assert not pin_fields(root, script)
    assert root.find("Element/Identifier") is None
print("PASS rejected reference pins survive dispatch and imported or disabled fields stay untouched")
