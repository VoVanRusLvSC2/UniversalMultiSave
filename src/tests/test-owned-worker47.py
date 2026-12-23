"""An installed async worker has one closed handle and no dynamic subscribers."""
import sys
from pathlib import Path

import xml.etree.ElementTree as ET
from ums_scenario.waits import expand_waits
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState
source="""trigger task = null;
void Begin(){if(task==null){task=TriggerCreate("Run");}TriggerExecute(task,false,false);}
bool Run(bool testConds,bool runActions){
    Wait(1.0,c_timeGame);
    Reward();
    return true;
}
void InitMap() {}
"""
state=ScriptState()
_,runtime,log=expand_waits(ET.fromstring("<TriggerData><Root/></TriggerData>"),source,worker_triggers=state.worker_triggers)

from ums_scenario.frontend.recovery_ast import index
assert state.worker_triggers=={"task":("Run",1)}
state.rows=[("task","trigger",())]
code,report=generate(source,[],[],expanded=True,scripts=state)
assert "WorkerTrigger\ttask\tRun\t1" in report
assert "Reward()" not in code
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_private_workers,tokens,pairs
def audit(script):
    stream=list(tokens(script))
    verify_private_workers(stream,pairs(stream),[["task","Run","1"]])
audit(runtime+code)
for bad in [
    runtime.replace('task=TriggerCreate("Run")','task=TriggerCreate("Other")')+code,
    runtime.replace('uwMap[1]=task','uwMap[2]=task')+code,
    runtime+code.replace('UMS_RegisterTrigger(k,task)',''),
    runtime+code.replace('TriggerGetFunction(task)','TriggerGetFunction(other)',1),
]:
    try: audit(bad)
    except ValueError: continue
    raise AssertionError("Corrupt private worker accepted")
for bad in [
    source.replace("Reward();","TriggerDestroy(TriggerGetCurrent());"),
    source+'void Reward(){TriggerDestroy(TriggerGetCurrent());}',
    source+'void Alias(){trigger other=task;}',
    source+'void Register(){TriggerAddEventMapInit(task);}',
]:
    assert not index(bad)["closedLazy"]
print("PASS private worker identity, initial binding, registration, transitive escapes and restore guards")
