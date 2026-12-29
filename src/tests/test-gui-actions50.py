"""Graph ownership across fallback handlers and detached editor definitions."""
import xml.etree.ElementTree as ET

from ums_scenario.waits import guard_waits, prune_actions

# Editing a shared wait in place would guard the second handler as well.
shared = ET.fromstring("""<T>
<Element Type="Trigger" Id="T1"><Action Type="FunctionCall" Id="A"/></Element>
<Element Type="Trigger" Id="T2"><Action Type="FunctionCall" Id="A"/></Element>
<Element Type="FunctionCall" Id="A"><FunctionDef Library="Ntve" Id="00000242"/></Element>
</T>""")
original = ET.tostring(shared)
statement = "Wait(4.0, c_timeGame);"
assert guard_waits(shared, shared[0], statement) == (statement, 0)
assert ET.tostring(shared) == original
# Ambiguous definitions can have distinct children. Neither may be pruned.
duplicates = ET.fromstring("""<Library Id="L"><Root/>
<Element Type="FunctionCall" Id="D"><Parameter Type="Param" Id="P1"/></Element>
<Element Type="FunctionCall" Id="D"><Parameter Type="Param" Id="P2"/></Element>
<Element Type="Param" Id="P1"/><Element Type="Param" Id="P2"/>
<Element Type="Comment" Id="dead"/>
</Library>""")
assert prune_actions(duplicates) == 1
assert [e.get("Id") for e in duplicates.findall("Element")] == ["D","D","P1","P2"]
print("PASS shared waits and ambiguous parameter graphs preserve editor definitions")
