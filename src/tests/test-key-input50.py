"""Preserve evaluated startup key selectors across repeated loads."""
import quickjs
from ums_scenario.frontend.recovery_ast import index, permanent_triggers, startup_key_inputs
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
    TriggerAddEventKeyPressed(gt_Key,c_playerAny,EventKeyPressed(),true,c_keyModifierStateRequire,c_keyModifierStateExclude,c_keyModifierStateExclude);
}
void InitTriggers(){gt_Key_Init();}
void InitMap(){InitTriggers();}
"""
scripts=ScriptState()
code,runtime=observe(source,source,"",{},scripts)
adapter,report=generate(source,(),(),expanded=True,scripts=scripts)

assert "gt_Key" not in permanent_triggers(source)
for game, libraries in (
    (source.replace("EventKeyPressed()", "0"), {}),
    (source.replace("StateRequire", "StateExclude"), {}),
    (source, {"lib.galaxy": "void test(){ TriggerDestroy(gt_Key); }"}),
):
    state=ScriptState()
    assert observe(source,game,"",libraries,state)==(game,"")
    assert not state.key_inputs
assert "Supported\ttrigger\tgt_Key" in report
assert "KeyInput50\ttrigger\tgt_Key" in report
packed=runtime+code+adapter
assert not index(packed)["errors"]
assert packed.count("EventKeyPressed()")==1
stream=list(tokens(packed))
verify(stream,pairs(stream),report.splitlines())
for changed in (
    source.replace("EventKeyPressed()","Unknown()"),
    source.replace("c_playerAny","Unknown()"),
    source.replace("gt_Key_Init();","gt_Key_Init();gt_Key_Init();"),
    source.replace("gt_Key_Init();","gt_Key_Init();TriggerDestroy(gt_Key);"),
    source.replace("gt_Key_Init();","gt_Key_Init();TriggerEnable(gt_Key,true);TriggerAddEventKeyPressed(gt_Key,1,1,true,1,1,1);"),
    source+"int EventKeyPressed(){return 0;}",
    source+"void f(){int EventKeyPressed;}",
):
    assert not startup_key_inputs(changed),changed
for old,new in (("EventKeyPressed()","0"),("umsk50Count1+=1","umsk50Count1+=2"),
                ("UMS_SaveString(k+\"Key50\"","UMS_SaveString(k+\"Other\""),
                ("UMS_LoadString(k+\"Key50\"","UMS_LoadString(k+\"Other\"")):
    assert old in packed
    stream=list(tokens(packed.replace(old,new)))
    try:
        verify(stream,pairs(stream),report.splitlines())
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS startup key ownership, AST rejection and damaged packed registration")

vm=quickjs.Context()
install(vm,runtime.replace("trigger umsk50Owner1;", "int umsk50Owner1;").replace("int umsk50","let umsk50").replace("trigger handler","int handler"))
install(vm,"void Save(){\n"+template("KeyInputSave50",1,"gt_Key")+"}\n"+
           "bool Check(){\n"+template("KeyInputCheck50",1,"gt_Key")+"return true;\n}")
vm.eval("""
let calls=0,gt_Key=43,k="a",bank=new Map(),error="";
const IntToString=String;
function TriggerAddEventKeyPressed(t,p,key,down,a,b,c){
    if(t!==gt_Key||p!==-1||key!==0||!down||a!==1||b!==2||c!==2)throw Error("args");
    calls++;
}
const UMS_SaveString=(key,v)=>bank.set(key,v),UMS_LoadString=key=>bank.get(key)||"";
const DataTableSetString=(_,key,msg)=>error=msg;
umsk50Count1=0;
UMSK50_Listen1(gt_Key,-1,0,true,1,2,2);
Save();
for(let n=0;n<100;n++) if(!Check())throw Error("lost key zero");
if(calls!==1||error)throw Error("repeated registration");
bank.delete("aKey50");if(Check())throw Error("missing");
bank.set("aKey50","1");if(Check())throw Error("changed");
bank.set("aKey50","0");gt_Key++;if(Check())throw Error("wrong owner");
gt_Key--;UMSK50_Listen1(gt_Key,-1,0,true,1,2,2);
if(Check())throw Error("duplicate");
""")
print("PASS key zero, 100 preflights, changed key, owner mismatch and duplicate")
