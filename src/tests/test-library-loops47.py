"""Exercise generated library waits, including the first start before UMS install."""

from collections import Counter
import quickjs

from ums_scenario.analysis.library_loops import candidates
from ums_scenario.compiler.library_loops import lower
from ums_scenario.compiler.frames import frame_io
from ums_scenario.frontend.recovery_ast import index

LIB = """trigger libX_gt_Periodic;
bool Worker(bool testConds,bool runActions){
    int tick;
    if(!runActions){return true;}
    while(true){
        tick=tick+1;
        if(ModI(tick,5)==0){ TriggerExecute(listener,true,false); }
        Wait(1.0,c_timeGame);
    }
    return true;
}
void Register(){
    libX_gt_Periodic=TriggerCreate("Worker");
    TriggerEnable(libX_gt_Periodic,false);
}
"""
SOURCE = """void Start(){TriggerExecute(libX_gt_Periodic,true,false);}
void Cancel(){TriggerStop(libX_gt_Periodic);}"""
HANDLE = "libX_gt_Periodic"


def select(lib=LIB, source=SOURCE):
    return candidates({"LibX.galaxy":lib}, source, {HANDLE:["Worker",[]]},
                      {HANDLE:"Worker"},{HANDLE:"Wait"})


plans = select()
assert plans[HANDLE].uses == Counter(TriggerExecute=1,TriggerStop=1)
for bad in [
    "void Toggle(){TriggerEnable(libX_gt_Periodic,true);}",
    "void Drop(){TriggerDestroy(libX_gt_Periodic);}",
    "void Observe(){TriggerGetExecCount(libX_gt_Periodic);}",
    "void Use(){TriggerExecute(libX_gt_Periodic,true,false);}",
    "void Alias(){trigger other;other=libX_gt_Periodic;}",
    "void Direct(){Worker(true,true);}",
]:
    assert not select(LIB+bad),bad
for bad in ("TriggerStop(other);","TriggerEnable(libX_gt_Periodic,false);",
            "TriggerExecute(libX_gt_Periodic,true,true);","Observe(libX_gt_Periodic);"):
    assert not select(source=SOURCE.replace("TriggerExecute(libX_gt_Periodic,true,false);",bad))
assert not select(LIB.replace("tick=tick+1;", "tick=EventPlayer();"))
assert not select(LIB.replace("tick=tick+1;", "tick=Other();"))
assert not select(LIB.replace("listener,true,false", "listener,true,true"))
print("PASS library dispatch requires closed start and stop sites, no events, aliases, nested waits or direct calls")

original = {1:("host", SOURCE, 0, {})}
for broken in (SOURCE.replace("TriggerStop(libX_gt_Periodic);",""),
               SOURCE.replace("TriggerStop(libX_gt_Periodic);","Drop(libX_gt_Periodic);")):
    table = {1:("host",broken,0,{})}
    before = table.copy()
    report = []
    assert lower(table,"",SOURCE,2,plans,report)==([],[],[])
    assert table==before and "LibraryDispatchDeferred" in report[0]
report=[]
workers = original.copy()
decl, install, callbacks = lower(workers,"",SOURCE,2,plans,report)
assert len(workers)==2 and len(callbacks)==len(decl)==len(install)==1,report
assert "TriggerExecute(UMSW_Library2(),true,false);" in workers[1][1]
assert "TriggerStop(UMSW_Library2());" in workers[1][1]
assert workers[2][3]=={"int":1}
assert HANDLE not in workers[1][1] and "uwDataint1[uwSlot]=tick" in workers[2][1]
runtime="\n".join(decl+[frame_io(workers,0,install=install)]+callbacks)
assert not index(runtime)["errors"]
print("PASS start and stop rewritten together, partial lowering discarded before modifying callers")

import re
def js(text):
    text = re.sub(r"^(?:bool|void|trigger) (\w+)\(",r"function \1(",text,flags=re.M)
    text = re.sub(r"    (int|fixed) (\w+);",r"    let \2=0;",text)
    return text.replace("bool testConds,bool runActions","testConds,runActions")


vm=quickjs.Context()
vm.eval("""
let listener={},libX_gt_Periodic={},uwMap=[], creations=0,stops=0,rewards=0;
let uwDataint1=[],uwDeadline=[],uwStep=[],resume=false,claimed=false;
function check(b){if(!b)throw Error('mismatch')}
function TriggerCreate(name){creations++;return {name,live:true};}
function TriggerEnable(t,b){t.on=b;}
function TriggerIsEnabled(t){check(t===libX_gt_Periodic);return false;}
function TriggerExecute(t,c,async){
    check(!async);
    if(t===listener){rewards++;return;}
    check(t===uwMap[2]&&t.live);
    globalThis[t.name](c,true);
}
function TriggerStop(t){check(t===uwMap[2]&&t.live);t.live=false;stops++;}
function UMS_IsLoading(){return false;}
function UMSX_Held(){return false;}
function UMSW_Claim(id){check(id===2);claimed=resume;return claimed?1:0;}
function UMSW_Sleep(slot,delay){
    check(slot===1 && delay===1);
    let r=claimed;claimed=false;return r;
}
function UMSW_Park(id,step,delay,t){
    check(id===2 && step===1 && t===uwMap[2] && t.live);
    uwStep[1]=step;uwDeadline[1]=delay;return 1;
}
function GameGetMissionTime(){return 0;}
function ModI(a,b){return a%b;}
""")
vm.eval(js(workers[1][1]+"\n"+workers[2][1]+"\n"+callbacks[0]))
vm.eval("""
Start();
check(uwDataint1[1]===1);
""" + install[0] + """
check(creations===1 && !uwMap[2].on);
resume=true;
for(let n=2;n<=101;n++){
    if(n===51){uwMap=[];UMSW_Library2();}
    const saved=uwDataint1[1],before=rewards;
    TriggerExecute(uwMap[2],false,false);
    check(uwDataint1[1]===n && rewards===Math.floor(n/5));
    uwDataint1[1]=saved;rewards=before;
    TriggerExecute(uwMap[2],false,false);
    check(uwDataint1[1]===n && rewards===Math.floor(n/5));
}
Cancel();
check(stops===1&&creations===2&&!uwMap[2].live);
""")
print("PASS generated asynchronous callback x100 restored counter, one effect per interval, fresh session and stop")

import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_library_dispatches, tokens, pairs
def audit(script):
    stream = list(tokens(script))
    return verify_library_dispatches(stream,pairs(stream),report)
assert audit(runtime)==1
for before, after in (
    ("TriggerExecute(UMSW_Library2()", "TriggerExecute(libX_gt_Periodic"),
    ("TriggerStop(UMSW_Library2()", "TriggerStop(libX_gt_Periodic"),
    ("return UMSW_Run2()", "return true"),
    ("UMSW_Claim(2)", "UMSW_Claim(3)"),
    ("UMSW_Park(2,1,uwDelay,uwMap[2])", "UMSW_Park(2,1,uwDelay,uwMap[1])"),
    ("uwLimit[2]=1;", "uwLimit[2]=0;"),
    ("TriggerIsEnabled(libX_gt_Periodic)", "true"),
):
    assert before in runtime
    try:
        audit(runtime.replace(before,after))
    except ValueError:
        continue
    raise AssertionError(before)
print("PASS packed callback audit rejects missing hooks, wrong host, disabled owner or unconverted stop")

clock_lib = "timer clock;\n" + LIB.replace("tick=tick+1;", "tick=tick+FixedToInt(TimerGetElapsed(clock));")
clock_lib = clock_lib.replace("void Register(){","void Register(){clock=TimerCreate();")
main = SOURCE+"\nvoid InitMap(){Register();}"
transfer = select(clock_lib,main)
assert transfer[HANDLE].clocks==("clock",),transfer
for other in ("TimerGetElapsed(clock);","TimerStart(clock,10.0,false,c_timeReal);","Other(clock);"):
    rejected = select(clock_lib+"\nvoid OtherUse(){"+other+"}", main)
    assert not rejected[HANDLE].clocks,other
report.append("LibraryClockRead\ttimer\tclock\tUMSW_Run2")
with_clock=runtime.replace("tick=tick+1;", "tick=tick+FixedToInt(UMSX_TimerGetElapsed(clock));")
assert audit(with_clock)==1
for broken in (runtime, with_clock.replace("UMSX_TimerGetElapsed", "TimerGetElapsed"),
               with_clock+"void Leak(){TimerGetElapsed(clock);}"):
    try:
        audit(broken)
    except ValueError:
        continue
    raise AssertionError("unconverted timer access")
assert plans[HANDLE].owner==2
assert not lower({},SOURCE,SOURCE,2,plans,[])[0]
assert not plans[HANDLE].owner
print("PASS external timer reader proof requires an installed owner and no access from unconverted code")

# Two dispatchers in one Unicode caller share AST positions. A rejected
# candidate must neither consume an ID nor shift the surviving edits.
from copy import deepcopy
other = "libY_gt_Loop"
both = "// 🟢\n" + SOURCE + "\n" + SOURCE.replace(HANDLE, other).replace("Start", "StartY").replace("Cancel", "CancelY")
for partial in (False, True):
    text = both.replace("TriggerStop(" + HANDLE + ");", "") if partial else both
    table = {1: ("host", text, 0, {})}
    candidates2 = {other: deepcopy(plans[HANDLE]), HANDLE: deepcopy(plans[HANDLE])}
    notes = []
    lower(table, "", text, 2, candidates2, notes)
    assert candidates2[other].owner == (2 if partial else 3), notes
    assert candidates2[HANDLE].owner == (0 if partial else 2), notes
    assert table[1][1].count("UMSW_Library2()") == 2
    assert table[1][1].count("UMSW_Library3()") == (0 if partial else 2)
    assert (HANDLE in table[1][1]) == partial
    assert other not in table[1][1] and table[1][1].startswith("// 🟢")
print("PASS shared AST offsets and owner reuse across accepted and deferred library loops")

# Two elapsed reads on one line are separate effects. A second owner of that
# clock, even one that can also be lowered, makes the clock binding ambiguous.
twice = clock_lib.replace("TimerGetElapsed(clock)", "(TimerGetElapsed(clock)+TimerGetElapsed(clock))")
assert select(twice, main)[HANDLE].clocks == ("clock",)
shared = clock_lib + "\n" + LIB.replace(HANDLE, other).replace("Worker", "SecondWorker").replace(
    "Register", "RegisterY").replace("tick=tick+1;", "tick=tick+FixedToInt(TimerGetElapsed(clock));")
shared_plans = candidates(
    {"Both.galaxy": shared}, both + "\nvoid InitMap(){Register();RegisterY();}",
    {HANDLE: ["Worker", []], other: ["SecondWorker", []]},
    {HANDLE: "Worker", other: "SecondWorker"}, {HANDLE: "Wait", other: "Wait"},
)
assert set(shared_plans) == {HANDLE, other}
assert not any(item.clocks for item in shared_plans.values())
assert not candidates({"Lib.galaxy": LIB}, SOURCE, {HANDLE: ["Worker", ["TriggerAddEventMapInit"]]},
                      {HANDLE: "Worker"}, {HANDLE: "Wait"})
assert not select(LIB + "\nvoid Broken( {")
print("PASS repeated same-line timer reads, ambiguous owners, registered events and broken library AST")

# Exercise the production loader and registry together. Changing the same
# included path between builds must invalidate the clock proof.
from pathlib import Path
from tempfile import TemporaryDirectory
from ums_scenario.analysis.library_triggers import prove_bindings

with TemporaryDirectory() as folder:
    mod = Path(folder) / "Mod.SC2Mod"
    mod.mkdir()
    path = mod / "LibX.galaxy"
    for extra_reader in (False, True, False):
        extra = "\nvoid Inspect(){ TimerGetElapsed(clock); }" if extra_reader else ""
        path.write_text(clock_lib + extra, encoding="utf-8")
        waits, loops = {}, {}
        proof = prove_bindings('include "LibX"\n' + main, [Path(folder)], [mod],
                               {HANDLE: "Worker"}, {}, [], waits=waits, loops=loops)
        assert HANDLE in waits and HANDLE in loops, (proof, waits, loops)
        assert loops[HANDLE].clocks == (() if extra_reader else ("clock",))
print("PASS native dependency registry invalidates changed reader ownership at the same path")

# The integrated path must not publish library ownership before final checks.
import xml.etree.ElementTree as ET
from unittest.mock import patch
from ums_scenario.waits import expand_waits
from ums_scenario.native import core

host = """trigger gt_Main;
bool gt_Main_Func(bool testConds,bool runActions){
    // Actions
    if(!runActions){return true;}
    Wait(1.0,c_timeGame);
    TriggerExecute(libX_gt_Periodic,true,false);
    Wait(2.0,c_timeGame);
    TriggerStop(libX_gt_Periodic);
    return true;
}
void gt_Main_Init(){gt_Main=TriggerCreate("gt_Main_Func");}
void InitTriggers(){gt_Main_Init();}
void InitMap(){InitTriggers();}
"""
xml = '<T><Root><Item Type="Trigger" Id="A"/></Root><Element Type="Trigger" Id="A"/></T>'
integrated = select(LIB, host)
emit = core.frame_runtime
def broken_dispatch(ast, workers, fields):
    return emit(ast, workers, dict(fields, callbacks=["bool UMSW_Run2(){return true;}"]))

integrated[HANDLE].owner = 42
with patch.object(core, "frame_runtime", side_effect=broken_dispatch):
    try:
        expand_waits(ET.fromstring(xml), host, library_loops=integrated)
    except ValueError as exc:
        assert "duplicate wait worker" in str(exc), exc
    else:
        raise AssertionError("invalid library dispatch accepted")
assert integrated[HANDLE].owner == 42
_, generated, review = expand_waits(ET.fromstring(xml), host, library_loops=integrated)
assert integrated[HANDLE].owner == 2, review
assert "TriggerExecute(UMSW_Library2(),true,false)" in generated
assert "TriggerStop(UMSW_Library2())" in generated
assert "LibraryDispatch\t1\t" + HANDLE in review
print("PASS native assembly publishes library ownership only after final worker verification")
