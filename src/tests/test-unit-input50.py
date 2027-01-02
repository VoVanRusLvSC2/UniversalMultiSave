"""Require one proven null startup selector and an unchanged placed subscription."""
import quickjs
from ums_scenario.frontend.recovery_ast import index, permanent_triggers, startup_unit_inputs
from ums_scenario.verification.key_inputs import verify
from ums_scenario.compiler.key_inputs import template
from ums_scenario.parser.lexer import tokens,pairs
from widget_vm48 import install
from ums_scenario.compiler.key_inputs import observe
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
source="""
trigger gt_Key;
bool gt_Key_Func(bool testConds,bool runActions){return true;}
void gt_Key_Init(){
    gt_Key=TriggerCreate("gt_Key_Func");
    TriggerAddEventUnitRegion(gt_Key,UnitRefFromUnit(EventUnit()),RegionFromId(7),true);
}
void InitTriggers(){gt_Key_Init();}
void InitMap(){InitTriggers();}
"""

state=ScriptState()
state.region_ids=(7,)
code,runtime=observe(source,source,"",{},state)
assert state.unit_inputs and not state.key_inputs
adapter,report=generate(source,(),(),expanded=True,scripts=state)
packed=runtime+code+adapter
assert "Supported\ttrigger\tgt_Key" in report and "UnitInput50\ttrigger" in report
assert not index(packed)["errors"]
def check(program):
    stream=list(tokens(program))
    verify(stream,pairs(stream),report.splitlines())

check(packed)
for a,b in (("EventUnit()","Other()"),("RegionFromId(7)","RegionFromId(8)"),
            ("umse50Count1+=1","umse50Count1+=2"),("UMSE50_Unit1()","NoSelector()"),
            ("umse50Samples1!=1","false")):
    assert a in packed
    try:
        check(packed.replace(a,b))
    except ValueError:
        continue
    raise AssertionError(a)
for bad in (source.replace("EventUnit()","SomeUnit()"),source.replace("RegionFromId(7)","RegionFromId(8)"),
            source.replace("InitTriggers();","InitTriggers();InitTriggers();"),
            source+"void Later(){TriggerDestroy(gt_Key);}",
            source+"unit EventUnit(){return null;}"):
    assert not startup_unit_inputs(bad,(7,)),bad
print("PASS startup unit selector, placed identity, ownership, changed context and packed guards")

import re
vm=quickjs.Context()
body=re.sub(r"\b(unitref|unit|trigger|region) ", "int ",runtime)
install(vm,body.replace("int umse50","let umse50").replace("bool umse50","let umse50"))
install(vm,"void Save(){\n"+template("UnitInputSave50",1,"gt_Key")+"}\n"+
           "bool Check(){\n"+template("UnitInputCheck50",1,"gt_Key")+"return true;\n}")
vm.eval("""
let calls=0,reads=0,gt_Key=123,k='A',bank={},error='',value=null;
function EventUnit(){reads++;return value;}
function UMSX_TriggerAddEventUnitRegion(owner,ref,area,enter){
    if(owner!==gt_Key||ref!==value||area!==7||!enter)throw Error('arguments');
    calls++;
}
const UMS_SaveInt=(name,v)=>bank[name]=v,UMS_LoadInt=name=>bank[name]||0;
const DataTableSetString=(_,name,msg)=>error=msg;
umse50Count1=umse50Samples1=0;
UMSE50_Listen1(gt_Key,UMSE50_Unit1(),7,true);
Save();
for(let i=0;i<100;i++)if(!Check())throw Error('load');
if(calls!==1||reads!==1||error)throw Error('repeated selector');
bank={};
if(Check())throw Error('lost record');
value=45;
umse50Count1=umse50Samples1=0;
UMSE50_Listen1(gt_Key,UMSE50_Unit1(),7,true);
Save();
if(Object.keys(bank).length||!error)throw Error('non-null subscription');
""")
print("PASS single evaluation, 100 validations, non-null input and missing snapshot")

# Exercise the exact packed wrapper and snapshot phases against the
# native compiler's four event signatures, including changed operands.
for event, params, call, pick, tail in [
    ("UnitRegion", ",region area,bool enters", "UMSX_TriggerAddEventUnitRegion(handler,selector,area,enters)",
     "gv_team,1", ",RegionFromId(7),true"),
    ("UnitRangePoint", ",point center,fixed radius,bool enters",
     "UMSX_TriggerAddEventUnitRangePoint(handler,selector,center,radius,enters)",
     "gv_team,1", ",PointFromId(7),2.0,false"),
    ("UnitDied", "", "TriggerAddEventUnitDied(handler,selector)", "gv_team,1", ""),
    ("UnitCreated", ",string abilityFilter,string unitFilter",
     "TriggerAddEventUnitCreated(handler,selector,abilityFilter,unitFilter)",
     "libNtve_gf_ConvertUnitToUnitGroup(EventUnit()),gv_limits[0]", ',"Train",null'),
]:
    name="TriggerAddEvent"+event
    header=template("GroupInput",1,"gt_Key").replace("@params",params).replace("@call",call)
    arg=f"(gt_Key,UnitRefFromUnit(UnitGroupUnit({pick})){tail})"
    prior="(gt_Key,UnitRefFromUnit(EventUnit()),RegionFromId(7),true)"
    group_report=report.replace(prior,name+arg).replace(", TriggerAddEventUnitRegion.",", "+name+".")
    group_code=header+code.replace(prior.replace("EventUnit","UMSE50_Unit1"),
                                   arg.replace("UnitGroupUnit","UMSE50_Unit1"))+adapter
    def inspect_group(program, inventory):
        stream=list(tokens(program))
        verify(stream,pairs(stream),inventory.splitlines())
    inspect_group(group_code,group_report)
    altered = [
        (group_code.replace(pick,"other,2"),group_report),
        (group_code.replace(call,call.replace("handler","another")),group_report),
        (group_code.replace("umse50Empty1=value==null","umse50Empty1=true"),group_report),
        (group_code.replace("UnitGroupUnit(groupValue,indexValue)","UnitGroupUnit(groupValue,3)"),group_report),
        (group_code,group_report.replace(name+arg,"TriggerAddEventUnknown"+arg)),
        (group_code,group_report.replace(pick,"other,1")),
        (group_code+name+arg+";",group_report),
    ]
    if tail:
        altered.append((group_code.replace(tail,",null"),group_report))
    for program, inventory in altered:
        try:
            inspect_group(program, inventory)
        except ValueError:
            continue
        raise AssertionError((event,inventory))
print("PASS group subscriptions reject changes to the selector, event, arguments and registration count")
