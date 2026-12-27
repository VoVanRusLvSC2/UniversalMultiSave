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
function TriggerAddEventUnitRegion(owner,ref,area,enter){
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
