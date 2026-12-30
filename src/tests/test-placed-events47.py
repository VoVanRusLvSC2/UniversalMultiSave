from ums_scenario.rewind import rewind_handlers
from ums_scenario.templates import Lifecycle

code = """
trigger gt_watch;
void Watch() {
    gt_watch=TriggerCreate("gt_watch_Func");
    TriggerAddEventUnitRange(gt_watch,null,UnitFromId(55),2.5,true);
    TriggerAddEventUnitSelected(gt_watch,UnitRefFromUnit(UnitFromId(42)),c_playerAny,true);
    TriggerAddEventUnitCargo(gt_watch,UnitRefFromUnit(UnitFromId(43)),false);
    TriggerAddEventUnitRange(gt_watch,null,UnitFromId(56),Radius(),true);
    TriggerAddEventUnitRange(gt_watch,GetFilter(),UnitFromId(57),2.5,true);
    TriggerAddEventUnitRange(gt_watch,null,UnitFromId(58),2.5,ShouldRun());
}
void InitMap(){Watch();}
"""
def replay(src):
    return rewind_handlers(src, "void Capture(){UMS_RegisterTrigger(k,gt_watch);}", Lifecycle())[0]
out=replay(code)
assert "TriggerAddEventUnitRange(gt_watch,null,u, 2.5, true)" in out, out
assert "TriggerAddEventUnitSelected(gt_watch,UnitRefFromUnit(u), c_playerAny, true)" in out
assert "TriggerAddEventUnitCargo(gt_watch,UnitRefFromUnit(u), false)" in out
assert out.count("TriggerAddEvent")==3
assert "Radius" not in out and "GetFilter" not in out and "ShouldRun" not in out
assert "TriggerAddEvent" not in replay(code.replace("Watch();", "if(b){Watch();}"))
assert "TriggerAddEventUnitSelected" not in replay("int c_playerAny;"+code)
assert "TriggerAddEventUnitRange" not in replay(code+"void TriggerAddEventUnitRange(){}")
print("PASS startup range centers and placed unit event signatures, excluding computed filters and shadows")

# SDK metadata omits the trigger. Both the client and the editor include it.
spend = code.replace("TriggerAddEventUnitCargo(gt_watch,UnitRefFromUnit(UnitFromId(43)),false)",
                     "TriggerAddEventUnitSpendVital(gt_watch,UnitRefFromUnit(UnitFromId(43)),2)")
assert "TriggerAddEventUnitSpendVital(gt_watch,UnitRefFromUnit(u), 2)" in replay(spend)
for bad in (spend.replace(")),2)", ")),Next())"),
            spend.replace("SpendVital(gt_watch,", "SpendVital("),
            spend+"void TriggerAddEventUnitSpendVital(){}"):
    assert "TriggerAddEventUnitSpendVital" not in replay(bad)
print("PASS corroborated unit event signature preserves its trigger, placed unit and filter")

pair = """
trigger gt_A;
trigger gt_Z;
void Alpha(){TriggerAddEventUnitDied(gt_A,UnitRefFromUnit(UnitFromId(55)));}
void Last(){TriggerAddEventUnitDied(gt_Z,UnitRefFromUnit(UnitFromId(55)));}
void InitMap(){Last(); Alpha();}
"""
ordered,_ = rewind_handlers(pair,"void Save(){UMS_RegisterTrigger(k,gt_A);UMS_RegisterTrigger(j,gt_Z);}",Lifecycle())
assert ordered.index("TriggerAddEventUnitDied(gt_Z")<ordered.index("TriggerAddEventUnitDied(gt_A")
print("PASS replacement listeners preserve startup invocation order across functions")

import quickjs
vm=quickjs.Context()
vm.eval("""
let gt_A=1,gt_Z=2,generation=0,events=[];
function TriggerActiveCount(t){return 0;}
function UMS_Placed(id){return generation ? generation+'_'+id : null;}
function UnitRefFromUnit(u){if(!u)throw Error('Missing unit');return u;}
function TriggerAddEventUnitDied(t,u){events.push(t);}
"""+ordered.split('void Save()')[0].replace('void ','function ').replace('unit ','let '))
vm.eval("""
for(let i=1;i<=100;i++){
    generation=i;UMSR_Rebind();UMSR_Rebind();
    generation=0;UMSR_Rebind();
    generation=i;UMSR_Rebind();
}
""")
assert vm.eval("events.length===200 && events.every((x,i)=>x===(i%2===0?2:1))")
print("PASS generated listener replay x100 follows replacements without duplicate registrations")

vital_replay = replay("""
trigger gt_watch;
void Watch(){
    gt_watch=TriggerCreate("gt_watch_Func");
    TriggerAddEventUnitSpendVital(gt_watch,UnitRefFromUnit(UnitFromId(42)),2);
}
void InitMap(){Watch();}
""")
vital_vm = quickjs.Context()
vital_vm.eval("""
let gt_watch=7, generation=0, events=[];
function UMS_Placed(id){return generation ? generation+'_'+id : null;}
function UnitRefFromUnit(u){return u;}
function TriggerAddEventUnitSpendVital(t,u,filter){events.push([t,u,filter]);}
""" + vital_replay.split("void Capture()")[0].replace("void ", "function ").replace("unit ", "let "))
assert vital_vm.eval("""
for(let i=1;i<=100;i++){
    generation=i; UMSR_Rebind(); UMSR_Rebind();
    generation=0; UMSR_Rebind();
    generation=i; UMSR_Rebind();
}
events.length===100 && events.every(([t,u,f],i)=>t===7 && u===(i+1)+'_42' && f===2)
""")
print("PASS 100 replacement units each receive one spend-vital listener with the original filter")

from ums_scenario.frontend.recovery_ast import permanent_triggers
from ums_scenario.rewind import rewind_facts
from ums_scenario.compiler.regions import placed_points
from tempfile import TemporaryDirectory
from pathlib import Path

closed = """
trigger gt_watch;
bool gt_watch_Func(bool testConds,bool runActions){return true;}
void Watch(){
    gt_watch=TriggerCreate("gt_watch_Func");
    TriggerAddEventUnitRange(gt_watch,null,UnitFromId(55),2.5,true);
    TriggerAddEventUnitDied(gt_watch,UnitRefFromUnit(UnitFromId(42)));
}
void InitMap(){Watch();}
"""
day = closed.replace("TriggerAddEventUnitRange(gt_watch,null,UnitFromId(55),2.5,true);",
                     "TriggerAddEventGameTimeEvent(gt_watch,1);").replace(
    "TriggerAddEventUnitDied(gt_watch,UnitRefFromUnit(UnitFromId(42)));", "")
assert permanent_triggers(day)["gt_watch"][1] == ["TriggerAddEventGameTimeEvent"]
for rejected in (day.replace("gt_watch,1", "gt_watch,Day()"),
                 day.replace("gt_watch,1", "gt_watch,1,1"),
                 day + "void TriggerAddEventGameTimeEvent(){}"):
    assert not permanent_triggers(rejected)
vital = day.replace("GameTimeEvent(gt_watch,1)", "UnitSpendVital(gt_watch,UnitRefFromUnit(UnitFromId(42)),2)")
vital_events = rewind_facts(vital)[-1]
assert vital_events == [["UnitSpendVital", "gt_watch", "42", ", 2", False]]
assert not permanent_triggers(vital)
assert permanent_triggers(vital, placed_listeners=vital_events)["gt_watch"][1] == ["TriggerAddEventUnitSpendVital"]
print("PASS confirmed event arities still require stable filters and exact ownership")

plan=rewind_facts(closed)
events=plan[-1]
assert len(events)==2
from ums_scenario.frontend.recovery_ast import _analysis
typed, subset = _analysis().placed_plan(closed, [], {events[0][2]})
assert typed[3] == list(map(tuple, events))
assert subset == [tuple(row) for row in events if row[2] == events[0][2]]
assert not _analysis().placed_plan(closed + "void Stop(){TriggerDestroy(gt_watch);}", [], {"42", "55"})[1]
assert not permanent_triggers(closed,placed_listeners=events[:1])
assert not permanent_triggers(closed.replace("2.5","2.7"),placed_listeners=events)
assert not permanent_triggers(closed.replace("2.5","Radius()"),placed_listeners=events)
assert not permanent_triggers(closed.replace("Watch();","Watch();TriggerDestroy(gt_watch);"),placed_listeners=events)
assert not permanent_triggers(closed.replace("Watch();","if(true){Watch();}"),placed_listeners=events)
assert not permanent_triggers(closed.replace(
    "2.5,true);","2.5,true);TriggerAddEventUnitRange(gt_watch,null,UnitFromId(55),2.5,true);"),placed_listeners=events)
assert sorted(permanent_triggers(closed,placed_listeners=events)["gt_watch"][3])==sorted(events)
with TemporaryDirectory() as work:
    path=Path(work)/"Objects"
    path.write_text('<Objects><ObjectUnit Id="42"/><ObjectPoint Id="55"/></Objects>')
    assert placed_points(Path(work),"ObjectUnit")== (42,)
    path.write_text('<Objects><ObjectUnit Id="42"/><ObjectUnit Id="42"/></Objects>')
    assert not placed_points(Path(work),"ObjectUnit")
required=[tuple(events[0])]
try:
    rewind_handlers(closed,"void Empty(){}",Lifecycle(),plan,required)
except ValueError as exc:
    assert "Missing generated subscription" in str(exc)
else:
    raise AssertionError("Missing refresh binding was accepted")
print("PASS placed event proof needs manifest, fixed filters, unique registrations and an emitted trigger binding")

import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_unit_events import verify_placed
report="PlacedSubscription\tgt_watch\t55\tUnitRange\t1\nPlacedSubscription\tgt_watch\t42\tUnitDied\t0"
packed=closed+replay(closed)+"void Restore(){ UMSR_Rebind(); }"
assert verify_placed(packed,report)==2
for edited in (packed.replace("UMS_Placed(55)", "UMS_Placed(42)"),
               packed.replace("null,u, 2.5","null,u, 2.6"),
               packed.replace(" UMSR_Rebind();",""),
               packed.replace("UnitFromId(55)","UnitFromId(56)")):
    try:
        verify_placed(edited,report)
    except ValueError:
        continue
    raise AssertionError("Corrupt placed subscription was accepted")
print("PASS packed subscription comparison rejects target, filter, original ID and restore hook changes")

# A range center is sampled when the listener is installed, not on reload.
from ums_scenario.frontend.recovery_ast import permanent_triggers, verify_worker
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
from ums_scenario.presentation import observed_calls
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_range_bindings,tokens,pairs
portal="""
const fixed dy=0.25;
trigger gt_gate;
bool Activate(bool testConds,bool runActions){return true;}
void InitMap(){
    gt_gate=TriggerCreate("Activate");
    TriggerAddEventUnitRangePoint(gt_gate,null,PointWithOffset(UnitGetPosition(UnitFromId(23)),0.0,dy),1.25,true);
}
"""
def anchored(src):
    facts={}
    permanent_triggers(src,unit_ids=(23,),range_points=facts)
    return facts
assert anchored(portal)=={"gt_gate":["23"]}
multiple=portal.replace('1.25,true);','1.25,true);TriggerAddEventUnitRangePoint(gt_gate,null,UnitGetPosition(UnitFromId(17)),2.0,false);')
locations={}
permanent_triggers(multiple,unit_ids=(17,23),range_points=locations)
assert locations=={"gt_gate":["23","17"]}
fixed=portal.replace("UnitGetPosition(UnitFromId(23))","PointFromId(93)")
assert "gt_gate" in permanent_triggers(fixed,point_ids=(93,))
assert not permanent_triggers(fixed,point_ids=(94,))
for invalid in [portal.replace("(23)", "(24)"),portal.replace("(23)", "(Next())"),
                portal.replace("const fixed", "fixed"),portal.replace("0.0,dy","0.0,GetOffset()"),
                portal+"point UnitGetPosition(unit u){return null;}",
                portal.replace("gt_gate,null","gt_gate,Other()"),
                portal.replace("true);","true);TriggerAddEventMapInit(gt_gate);")]:
    assert not anchored(invalid),invalid
script=ScriptState()
script.unit_ids=(23,)
code,report=generate(portal,(),(),expanded=True,scripts=script)
verify_worker(code)
assert "RangePointBinding\tgt_gate\tActivate\t23" in report,report
compiled=observed_calls(portal)+code
def validate_range(src):
    stream=list(tokens(src))
    verify_range_bindings(stream,pairs(stream),report.splitlines())
validate_range(compiled)
for invalid in [compiled.replace("UnitFromId(23)","UnitFromId(24)"),
                compiled.replace("UMSX_TriggerAddEventUnitRangePoint","TriggerAddEventUnitRangePoint"),
                compiled.replace('UMSX_RangeSnapshot(k,"Activate",1,false)','true'),
                compiled.replace('UMSX_RangeSnapshot(k,"Activate",1,true)','UMSX_RangeSnapshot(k,"Activate",2,true)')]:
    try:
        validate_range(invalid)
    except ValueError as err:
        assert "range" in str(err)
    else:
        raise AssertionError("incorrect range accepted")
print("PASS immutable range point, manifest, observer, stable key, preflight and callback lifetime")

from ums_scenario.rewind import rewind_facts
from check_unit_events import verify_placed
filtered=portal.replace("null,PointWithOffset(UnitGetPosition(UnitFromId(23)),0.0,dy)",
                        "UnitRefFromUnit(UnitFromId(55)),PointFromId(93)")
plan=rewind_facts(filtered,(93,))
assert len(plan[3])==1,plan
assert not rewind_facts(filtered,(94,))[3]
assert not rewind_facts(filtered+"point PointFromId(int i){return null;}",(93,))[3]
assert not rewind_facts(filtered.replace("(93)","(Next())"),(93,))[3]
script.point_ids=(93,)
script.placed_listeners=tuple(plan[3])
code,report=generate(filtered,(),(),expanded=True,scripts=script)
assert "PlacedSubscription\tgt_gate\t55\tUnitRangePoint" in report,report
rebound,_=rewind_handlers(filtered,code,Lifecycle(),plan,plan[3])
joined=observed_calls(filtered+rebound)+"\nvoid Post(){UMSR_Rebind();}"
assert verify_placed(joined,report)==1
for bad in (joined.replace("PointFromId(93)","PointFromId(94)",1),
            joined.replace("UnitRefFromUnit(u)","null")):
    try:
        verify_placed(bad,report)
    except ValueError:
        pass
    else:
        raise AssertionError("different rebind filters accepted")
print("PASS filtered unit range rebind requires the original point manifest and preserved unit filter")

def region_event(shape, body=""):
    event="TriggerAddEventUnitRegion(gt_gate,null,"+shape+",true);"
    return portal.split("TriggerAddEventUnitRangePoint(")[0]+event+"}"+body

for shape in ("RegionRect(1,2.0,3,4)", "RegionCircle(Point(2,3),0.5)"):
    sample=region_event(shape, "void Use(){RegionGetCenter(EventUnitRegion());}")
    assert "gt_gate" in permanent_triggers(sample)
    assert permanent_triggers(sample+"bool Same(region r){return EventUnitRegion()==r;}")
    for escape in ("Remember(EventUnitRegion());", "region r=EventUnitRegion();",
                   "RegionSetCenter(EventUnitRegion(),Point(0,0));","RegionLastCreated();"):
        assert not permanent_triggers(sample+"void Leak(){"+escape+"}"),escape
    assert not permanent_triggers(sample+"point RegionGetCenter(region r){return null;}")
for shape in ("RegionRect(1,2,Next(),4)", "RegionRect(1,2,3,524288)",
              "RegionCircle(Point(x,3),1)", "RegionCircle(Point(2,3),0)",
              "RegionCircle(UnitGetPosition(UnitFromId(23)),1)"):
    assert not permanent_triggers(region_event(shape)),shape
assert not permanent_triggers(region_event("RegionCircle(Point(2,3),1)",
           "point Point(fixed x,fixed y){return null;}"))
print("PASS literal region listeners require private geometry and read-only event use")

# A collision on the last expression must leave earlier parameters untouched.
import hashlib
import xml.etree.ElementTree as ET
from ums_scenario.rewind import rewrite_conditions

def condition_tree():
    return ET.fromstring("""<TriggerData>
        <Element Type="Trigger" Id="T"><Condition Type="FunctionCall" Id="F"/></Element>
        <Element Type="FunctionCall" Id="F">
            <Parameter Type="Param" Id="A"/>
            <Parameter Type="Param" Id="B"/>
            <Parameter Type="Param" Id="C" Library="Other"/>
        </Element>
        <Element Type="Param" Id="A"><ValueType Type="unit"/><ValueId Id="12"/></Element>
        <Element Type="Param" Id="B"><ValueType Type="unit"/><ValueId Id="13"/></Element>
        <Element Type="Param" Id="C"><ValueType Type="unit"/><ValueId Id="14"/></Element>
    </TriggerData>""")

condition_source = """bool gt_Entry_Func(bool testConds, bool runActions) {
    string desc = "// Actions";
    if(testConds){Check(UnitFromId(12),UnitFromId (13));}
    // Actions
    Run(UnitFromId(14));
}"""
gui = condition_tree()
collision = hashlib.sha256(b"argA").hexdigest()[:8].upper()
ET.SubElement(gui, "Element", Type="Param", Id=collision)
before = ET.tostring(gui)
try:
    rewrite_conditions(gui, condition_source)
except ValueError as exc:
    assert "already exists" in str(exc)
else:
    raise AssertionError("an editor parameter was overwritten")
assert ET.tostring(gui) == before
gui = condition_tree()
edited, changed = rewrite_conditions(gui, condition_source)
assert changed == 2 and edited.count("UMS_Placed") == 2
assert "Run(UnitFromId(14))" in edited
assert gui.find("Element[@Id='C']/ValueId").get("Id") == "14"
assert rewrite_conditions(gui, edited) == (edited, 0)
print("PASS atomic placed parameter collisions, imported references and literal condition scope")
