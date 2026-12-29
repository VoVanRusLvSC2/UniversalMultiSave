"""Exercise ownership at the GUI, include and dependency boundary."""
from xml.etree import ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.native import core


def block(parent, key, script):
    node = ET.SubElement(parent, "Element", Type="CustomScript", Id=key)
    ET.SubElement(node, "ScriptCode").text = script
    return node


root = ET.Element("TriggerData")
owner = ET.SubElement(root, "Library", Id="Stage")
observer = ET.SubElement(root, "Library", Id=core.OBSERVER_API)
body = ("const int libStage_N=2; struct libStage_Row { int rank; }; "
        "libStage_Row[libStage_N] libStage_gv_store; bank libStage_gv_profile;")
block(owner, "state", body)
block(root, "custom", "bool won; int removed;")
block(root, "import", 'include "A"')
block(root, "comment", '/*\ninclude "Missing"\n*/')
block(observer, "runtime", "int observerOnly;")
ET.SubElement(block(root, "disabled", "int disabled;"), "Disabled")
files = {
    "B.galaxy": "void Reader(){BankSave(activeProfile);} int next;",
    "A.galaxy": "bank idleProfile; bank activeProfile; int previous;",
}
export = body + " bool won; int disabled; int observerOnly;"
state = scan_scripts(root, export, files)
assert state.scripts == {"state", "custom", "import"}, state.scripts
assert state.unused_banks == {"idleProfile"}, state.unused_banks
assert [r[0] for r in state.rows] == [
    "idleProfile", "activeProfile", "previous", "next", "libStage_gv_store[i0].rank", "won"
], state.rows
assert state.rows[-2][2] == [("i0", "2")], state.rows[-2]
assert state.warnings == [
    "ExternalBank\tbank\tlibStage_gv_profile\tHandle only. Never rewind external files"
], state.warnings
assert scan_scripts(root, export, dict(reversed(list(files.items())))).rows == state.rows
print("PASS GUI, include and library ownership, cross-file bank references and deterministic order")
