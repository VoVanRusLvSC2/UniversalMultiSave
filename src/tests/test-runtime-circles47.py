"""An anonymous listener may be absent, repeated or first created after a checkpoint."""
import sys
import re
from pathlib import Path
import quickjs

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_circle_events import verify_circles
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.compiler.circles import instrument
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker,permanent_triggers
source="""
trigger gt_watch;
point[4] gv_centers;
bool Act(bool testConds,bool runActions) {return true;}
void InitMap(){gt_watch=TriggerCreate("Act");}
"""
runtime="""void UMSW_Run5() {
    TriggerAddEventUnitRegion(gt_watch,null,RegionCircle(gv_centers[1],1.0),true);
    TriggerAddEventUnitRegion(gt_watch,null,RegionCircle(gv_centers[2],1.0),true);
}
"""
src=source+runtime
state=ScriptState()
changed=instrument(src,runtime,state,{})
assert state.circle_events
code,report=generate(src,(),(),expanded=True,scripts=state)
verify_worker(changed+code)

assert not permanent_triggers(src)
from ums_scenario.templates import galaxy
wrapper=galaxy("VisionOwners")
external=runtime.replace("RegionCircle","UMSR47_RegionCircle")
assert instrument(src,external,ScriptState(),{})==external
assert instrument(src,external,ScriptState(),{},[wrapper,wrapper])==external
assert instrument(src,external,ScriptState(),{},[wrapper.replace("center,radius","center,1.0")])==external
assert "UMSC47_Circle1" in instrument(src,external,ScriptState(),{},[wrapper])
assert len(state.circle_events["gt_watch"][-1])==2

names={"gt_watch","Act"}
def included(owners, private=names):
    facts=ScriptState(include_names=names, private_include_names=private)
    return instrument(src,runtime,facts,{},owners)

assert included([source])==changed
assert included([source, source])==runtime
assert included([source], {"gt_watch"})==runtime
assert included([source+runtime])==runtime
assert included([source+runtime.replace("TriggerAddEvent","UMSX_TriggerAddEvent")])==runtime
assert included([source.replace('"Act"','"Other"')])==runtime
assert included([source.replace("trigger gt_watch;","")])==runtime
assert included([source+"void Broken( {"])==runtime
print("PASS private include can own a trigger only when all circle subscriptions moved to workers")
for extra in [
    "void Drop() { TriggerDestroy(gt_watch); }",
    "void Leak() { Store(gt_watch); }",
    "void Leak() { Store(EventUnitRegion()); }",
    "void Leak() { TriggerFind(\"Act\"); }",
    "void Leak() { TriggerWaitForTrigger(gt_watch,true); }",
    "void Leak() { TriggerAddEventMapInit(gt_watch); }",
    "void Leak() { RegionLastCreated(); }",
    "region RegionCircle(point p,fixed r) { return null; }",
]:
    assert not permanent_triggers(src+extra,dynamic_circles=True),extra
for other in [runtime.replace("true);","false);",1),runtime.replace("1.0","2.0",1),
              runtime.replace("null","UnitRefFromUnit(EventUnit())"),runtime.replace("gt_watch","foo",1),
              runtime.replace("gv_centers[2]","gv_centers[3]"),runtime+runtime.replace("Run5","Run6")]:
    assert instrument(src,other,ScriptState(),{})==other
assert instrument(src+"void Forget(){DataTableClear(true);}",runtime,ScriptState(),{})==runtime
assert instrument(src.replace("gt_watch","fresh"),runtime.replace("gt_watch","fresh"),ScriptState(),{})==runtime.replace("gt_watch","fresh")
print("PASS AST requires exclusive ownership, no filter, no escape and exact worker call sites")


def audit(text):
    stream=list(tokens(text))
    return verify_circles(stream,pairs(stream),report.splitlines())


packed=source+changed+code
from ums_scenario.presentation import observed_calls
assert audit(packed)==2
assert audit(source+changed+observed_calls(code))==2
for a,b in [
    ("UMSC47_IO1(2)","UMSC47_IO1(0)"),
    ("TriggerDestroy(gt_watch);",""),
    ("UMSC47_Circle1(gv_centers[2]","RegionCircle(gv_centers[2]"),
    ("gv_centers[1]","gv_centers[2]"),
    ("TriggerAddEventUnitRegion(fresh,null,shape,true)","TriggerAddEventUnitRegion(fresh,null,shape,false)"),
]:
    assert a in packed
    try:
        audit(packed.replace(a,b))
    except ValueError as exc:
        assert "circle" in str(exc)
    else:
        raise AssertionError(a)
print("PASS packed circle audit catches changed points, ownership, replay direction and missing phases")

io=code[code.index("bool UMSC47_IO1"):code.index("\n}",code.index("bool UMSC47_IO1"))+2]
def simulate(fragment):
    body=re.sub(r"\b(?:fixed|int|point|region|string|bool|trigger|void) (\w+)\(","function "+r"\1(",fragment)
    body=re.sub(r"\b(?:fixed|int|point|region|string|bool|trigger) (?=\w+[,\)])","",body)
    body=re.sub(r"\b(?:fixed|int|point|region|string|bool|trigger) ","let ",body)
    vm=quickjs.Context()
    vm.eval("""
const state={}, live=new Set();
let bank={},fail=false,active=0;
function check(v){if(!v) throw Error("circle replay");}
const IntToString=String,FixedToInt=Math.trunc,IntToFixed=Number,StringToInt=Number,
  StringLength=s=>s.length,StringWord=(s,n)=>s.split(" ")[n-1]??"",
  Point=(x,y)=>[x,y],PointGetX=p=>p[0],PointGetY=p=>p[1],
  DataTableSetString=(_,k,v)=>state[k]=v,DataTableGetString=(_,k)=>state[k]??"",
  DataTableValueRemove=(_,k)=>delete state[k],UMS_SaveString=(k,v)=>bank[k]=v,
  UMS_LoadString=k=>bank[k]??"",TriggerGetFunction=t=>t.name,TriggerActiveCount=t=>active,
  TriggerDestroy=t=>check(live.delete(t)),TriggerEnable=(t,b)=>t.on=b,
  RegionCircle=(p,r)=>fail?null:{x:p[0],y:p[1],r},
  TriggerAddEventUnitRegion=(t,u,a,enter)=>{check(live.has(t)&&u==null&&enter); t.events.push(a);};
function TriggerCreate(name){let t={name,events:[]};live.add(t);return t;}
let gt_watch=TriggerCreate("Act"),gv_centers=[null,[-5.25,1/4096],[200,31.5]];
"""+body+"""
umsc47Count1=0; umsc47Lost1=false;
const io=UMSC47_IO1;
for(let i=0;i<100;i++){
    check(io(0) && bank.Circles1==="0");
    const zero={...bank};
    UMSW_Run5(); UMSW_Run5();
    check(io(0) && bank.Circles1==="4");
    const saved={...bank},old=gt_watch;
    const coordinates=JSON.stringify(old.events);
    gv_centers[1][0]+=1;
    delete bank["Circles1.1"];
    check(!io(1) && !io(2) && gt_watch===old);
    bank={...saved,"Circles1.0":"999999 0 0 0"};
    check(!io(1));
    bank={...saved,Circles1:"-1"};
    check(!io(1));
    bank=zero; active=1; check(io(1)&&!io(2)); active=0;
    check(io(2)&&io(3)&&gt_watch!==old&&gt_watch.events.length===0);
    const fresh=gt_watch;
    bank=saved;fail=true;
    check(io(1)&&!io(2)&&gt_watch===fresh&&live.size===1);
    fail=false;
    check(io(2)&&io(3)&&JSON.stringify(gt_watch.events)===coordinates);
    const same=gt_watch;
    check(io(2)&&gt_watch===same&&live.size===1);
    bank=zero;
    check(io(2)&&io(3)&&live.size===1);
    UMSW_Run5();
    check(gt_watch.events.length===2 && !io(3));
    check(io(2)&&io(3)&&Object.keys(state).length===0);
}
""")


simulate(changed+io)
print("PASS 100 empty, repeated and replacement circle registration cycles, fresh host failure and corrupt records")
