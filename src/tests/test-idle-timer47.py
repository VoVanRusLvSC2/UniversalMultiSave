"""Check timer observations on action bodies, embedded libraries and GUI XML."""
import xml.etree.ElementTree as ET

from ums_scenario.analysis.actions import ACTION_IDS, API, adapter_id, route_libraries, route_xml
from ums_scenario.presentation import observed_calls

source = """void libDemo_Configure() {
    TimerStart(Next(),TimerGetRemaining(Read()),false,c_timeReal);
    TimerPause(Next(),TimerIsPaused(Read()));
    TimerRestart(Next());
    libNtve_gf_StopTimer(Next());
    Use(TimerGetDuration(Read())-TimerGetElapsed(Read()));
    Hint("TimerStart(Next())"); // TimerRestart(Next());
}"""
members = ["TimerStart","TimerGetRemaining","TimerPause","TimerIsPaused",
           "libNtve_gf_StopTimer","TimerRestart","TimerGetDuration","TimerGetElapsed"]
expected = source
for member in members:
    expected = expected.replace(member+"(", "UMSX_"+member+"(",1)
assert observed_calls(source)==expected
assert observed_calls(expected)==expected
root = ET.fromstring('<TriggerData><Library Id="Demo"><Element Type="CustomScript"><ScriptCode/></Element></Library></TriggerData>')
lib=root.find("Library")
lib.find(".//ScriptCode").text=source
assert route_libraries(root,source)==expected
assert lib.find(".//ScriptCode").text==expected
for name in members:
    call = ET.SubElement(lib,"Element",Type="FunctionCall")
    ET.SubElement(call,"FunctionDef",Library="Ntve",Id=ACTION_IDS[name])
route_xml(root)
for name, node in zip(members,lib.findall("Element/FunctionDef"),strict=True):
    assert node.get("Library")==API and node.get("Id")==adapter_id(name)
print("PASS timer starts, reads and pauses route once through nested calls, embedded code and GUI")
