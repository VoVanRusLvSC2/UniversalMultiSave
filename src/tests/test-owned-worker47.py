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

sync = source.replace("Wait(1.0,c_timeGame);","")
state = ScriptState()
state.rows=[("task","trigger",())]
_,runtime,_=expand_waits(ET.fromstring("<TriggerData><Root/></TriggerData>"),sync,worker_triggers=state.worker_triggers)
assert state.worker_triggers=={"task":("Run",None)},state.worker_triggers
code,report=generate(sync,[],[],expanded=True,scripts=state)
assert "ImmediateTrigger\ttask\tRun" in report and "Reward()" not in code
def check_sync(script):
    stream=list(tokens(script))
    verify_private_workers(stream,pairs(stream),[["task","Run",None]])
check_sync(code)
for expr in ['task=TriggerCreate("Run")','UMS_RegisterTrigger(k,task)','task==null','TriggerGetFunction(task)']:
    try: check_sync(code.replace(expr,"Other()",1))
    except ValueError: continue
    raise AssertionError(expr)
print("PASS immediate callback installed once before registration without a resume slot")

# Execute the actual generated lifecycle with an empty registry in a new game.
import quickjs
vm=quickjs.Context()
hooks=code[code.index("void UMS_AutoRefresh()"):].split("void UMS_AutoPrepare(")[0]
depth=0
for i in range(hooks.index("{",hooks.index("void UMS_AutoRestore()")),len(hooks)):
    depth += (hooks[i]=="{") - (hooks[i]=="}")
    if depth==0:
        hooks=hooks[:i+1]
        break
vm.eval("""
let task=null, created=0, rewards=0, stamp="", registry=new Map();
function TriggerCreate(cb){created++; return {cb};}
function TriggerGetFunction(t){return t.cb;}
function UMS_RegisterTrigger(k,t){registry.set(k,t);}
function UMS_SaveString(k,v){stamp=v;}
function UMS_LoadString(k){return stamp;}
function DataTableSetString(g,k,v){throw Error(v);}
function TriggerExecute(t){if (t.cb!=="Run") throw Error("wrong callback");rewards++;}
""" + sync[sync.index("void Begin"):sync.index("bool Run")].replace("void Begin","function Begin")
    + hooks.replace("void UMS_", "function UMS_").replace("string k;", "let k;"))
vm.eval("""
UMS_AutoRefresh(); Begin(); UMS_AutoSave();
let key=registry.keys().next().value;
task=null; registry.clear();
for (let i=0;i<100;i++){
    UMS_AutoRefresh(); UMS_AutoRestore();
    if (created!==2 || registry.size!==1 || registry.get(key)!==task || rewards!==1+i)
        throw Error("stale handle, duplicated callback or lost key");
    Begin();
}
""")
print("PASS immediate callback fresh session and 100 repeated restores without duplicate dispatch")
