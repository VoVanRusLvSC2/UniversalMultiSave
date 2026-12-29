"""Integration with actual Recovery rows, including typedef source locations."""
from xml.etree import ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts


root = ET.fromstring("""
<TriggerData>
    <Library Id="L">
        <Element Type="CustomScript" Id="A"><ScriptCode>int authored;</ScriptCode></Element>
    </Library>
    <Element Type="CustomScript" Id="D"><Disabled/><ScriptCode>int missing;</ScriptCode></Element>
</TriggerData>
""")
files = {
    "globals.galaxy": "typedef int[3] Group; Group row; bank userFile; bank idle;",
    "read.galaxy": "void Test(){ BankSave(userFile); }",
}
for includes in (files, dict(reversed(files.items()))):
    state = scan_scripts(root, "int authored; int missing;", includes)
    assert state.aliases == {"Group": ("int", ["3"])}
    assert state.rows == [
        ("row[i0]", "int", [("i0", "3")]),
        ("userFile", "bank", []),
        ("idle", "bank", []),
        ("authored", "int", []),
    ]
    assert state.scripts == {"A"}
    assert state.unused_banks == {"idle"}

state = scan_scripts(root, "void Open(){ BankSave(idle); }", files)
assert not state.unused_banks
print("PASS native ownership, array aliases, disabled blocks and inter-file bank usage")
