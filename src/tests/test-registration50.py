"""The callback identity must survive both GUI and script-only transformation."""
from pathlib import Path
from xml.etree import ElementTree as ET

from ums_scenario.compiler.custom import gate_callbacks, bind_local_entries
from ums_scenario.waits import wait_worker

program = '''// 🟩
trigger listener;
bool OnReward(bool check, bool run) {
    int amount = Price();
    if (!run) { return true; }
    Grant(amount);
    return true;
}
void Register() {
    listener = TriggerCreate("OnReward");
    TriggerAddEventMapInit(listener);
}
'''
def gate(src):
    files = {Path("Example.galaxy"): src}
    _, report = gate_callbacks(ET.Element("Root"), "", files, {"listener"})
    return next(iter(files.values())), report


guarded, report = gate(program)
assert len(report) == 1
assert guarded.index("UMSX_Held()") < guarded.index("Price()")
assert guarded.count("Price()") == 1 and guarded.count("Grant(amount)") == 1
assert gate(guarded) == (guarded, [])
assert gate(program + '\n// listener=TriggerCreate("OnReward");')[1] == report
assert gate(program + "\nvoid Reset() { listener=null; }")[1] == []
assert gate(program.replace("listener =", "other.listener ="))[1] == []
assert gate(program.replace("TriggerAddEventMapInit(listener);", "Use(listener);"))[1] == []

node = ET.fromstring("<Root><Element Type='CustomScript' Id='ABC'><ScriptCode/></Element></Root>")
xml = node.find("Element/ScriptCode")
xml.text = program
exported, rows = gate_callbacks(node, program, {}, {"listener"})
assert len(rows) == 1 and "UMSX_Held()" in xml.text
assert exported.count("UMSX_Held()") == 1 and exported.count("Price()") == 1

shared = program.replace("int amount = Price();", "int amount = 5;").replace(
    "Grant(amount);", "Wait(1,c_timeGame); Grant(amount);"
).replace("trigger listener;", "trigger listener;\ntrigger another;").replace(
    "TriggerAddEventMapInit(listener);", 'another=TriggerCreate("OnReward");'
)
def bind(source):
    files = {Path("Callbacks.galaxy"):source}
    workers = {}
    bindings, log = bind_local_entries(
        files, [("listener","OnReward",1),("another","OnReward",2)],
        {}, workers, 8, source, False, None, wait_worker,
    )
    return bindings, log, workers, next(iter(files.values()))


bound, log, workers, code = bind(shared)
assert bound["OnReward"] == [(8,"listener"),(9,"another")], log
assert set(workers) == {8,9}
assert code.count("TriggerGetCurrent()") == 2
assert "UMSW_Run8();" in code and "UMSW_Run9();" in code
direct = shared + "\nvoid Direct(){OnReward(false,true);}"
bound, log, workers, code = bind(direct)
assert code == direct and not bound and not workers and "direct callers" in log[0]
print("PASS pause guards, GUI mirror and independent registrations without double dispatch")

# Member and local registrations have no global ID. Keeping all sites in the
# source also preserves the dynamic observer's ability to see the invocation.
from ums_scenario.analysis.call_graph import custom_entries

for site in ('trigger local = TriggerCreate("OnReward");', 'record.member = TriggerCreate("OnReward");'):
    mixed = shared + "\nvoid Extra() { " + site + " }"
    registrations = list(custom_entries(mixed, {"OnReward"}))
    assert registrations[-1][0] is None
    for requests in (registrations, registrations[::-1]):
        files = {Path("Example.galaxy"): mixed}
        buffer = {}
        selected, _ = bind_local_entries(files, requests, {}, buffer, 1, mixed, False, None, wait_worker)
        assert not selected and not buffer and next(iter(files.values())) == mixed
print("PASS a local or member trigger keeps every registration of the same callback unmodified")
