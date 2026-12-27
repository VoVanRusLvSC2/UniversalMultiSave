"""Named regions may have a missing editor label at startup."""
from ums_scenario.compiler.named_inputs import observe, template
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens,pairs

source="""
trigger gt_Watch;
bool gt_Watch_Func(bool testConds,bool runActions){return true;}
void gt_Watch_Init(){
    gt_Watch=TriggerCreate("gt_Watch_Func");
    TriggerAddEventUnitRegion(gt_Watch,null,RegionFromName("a"),true);
    TriggerAddEventUnitRegion(gt_Watch,null,RegionFromName("b"),false);
}
void InitTriggers(){gt_Watch_Init();}
void InitMap(){InitTriggers();}
"""
scripts=ScriptState(region_ids=(4,9),region_names=("a",))
code,runtime=observe(source,source,"",{},scripts)
assert "gt_Watch" in scripts.named_inputs
adapter,report=generate(source,(),(),expanded=True,scripts=scripts)
packed=runtime+code+adapter
assert "Ordered region identities" in report
from ums_scenario.verification.named_inputs import verify
stream=list(tokens(packed))
verify(stream,pairs(stream),report.splitlines())
for old,new in (('"a"','"b"'),('RegionFromId(9)','RegionFromId(4)'),
                ('umsn50Count1+=1','umsn50Count1+=2'),('UMS_LoadString(k+"Areas50")','""')):
    assert old in packed
    stream=list(tokens(packed.replace(old,new)))
    try:
        verify(stream,pairs(stream),report.splitlines())
    except ValueError:
        continue
    raise AssertionError(old)

for variant in (source.replace('"a"', 'Unknown()'),source.replace('gt_Watch_Init();','gt_Watch_Init();gt_Watch_Init();'),
                source+'void Kill(){TriggerDestroy(gt_Watch);}',source.replace('null,Region','EventUnit(),Region')):
    state=ScriptState(region_ids=(4,9),region_names=("a",))
    observe(variant,variant,"",{},state)
    assert not state.named_inputs,variant

import quickjs
from widget_vm48 import install
vm=quickjs.Context()
install(vm,runtime.replace("region ","int ").replace("trigger ","int ").replace("int umsn","let umsn").replace("string umsn","let umsn"))
install(vm,"void Save(){\n"+template("NamedInputSave50",1,"gt_Watch",2)+"}\n"+
           "bool Check(){\n"+template("NamedInputCheck50",1,"gt_Watch",2)+"return true;\n}")
vm.eval("""
let gt_Watch=83,k="q",bank=new Map(),error="";
const IntToString=String,RegionFromId=id=>id+100;
const UMS_SaveString=(key,v)=>bank.set(key,v),UMS_LoadString=key=>bank.get(key)||"";
const DataTableSetString=(_,key,msg)=>error=msg;
function init(a,b){
    umsn50Count1=0;umsn50Areas1="";
    if(UMSN50_Read1(gt_Watch,a)!==a||UMSN50_Read1(gt_Watch,b)!==b)throw Error("selector");
}
init(104,null);Save();
if(error||bank.get("qAreas50")!==":6:1")throw Error("identity");
for(let n=0;n<100;n++) if(!Check())throw Error("missing null");
gt_Watch++;if(Check())throw Error("owner");
init(104,null);if(!Check())throw Error("fresh session");
init(null,104);if(Check())throw Error("order");
init(104,109);if(Check())throw Error("changed");
init(104,7);if(Check())throw Error("unplaced");
init(104,null);UMSN50_Read1(gt_Watch,null);if(Check())throw Error("duplicate");
init(104,null);bank.clear();if(Check())throw Error("lost bank");
""")
print("PASS startup region order, null, owner, fresh session, mutations and 100 preflights")
