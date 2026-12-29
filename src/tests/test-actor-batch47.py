"""Corruption in a late zone must be found before deleting the first live actor."""
import re
import quickjs
from ums_scenario.analysis.actor_batches import observe_batches
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.templates import Lifecycle

source = """
actor[2][4] models;
int[2] counts;
actor Spawn(string model) {
    actor a;
    libNtve_gf_CreateActorAtPoint(model, Point(0.0, 0.0));
    a=libNtve_gf_ActorLastCreated();
    return a;
}
void Register(int z,actor a) {
    models[z][counts[z]]=a;
    counts[z]+=1;
}
void First(){
    actor item;
    item=Spawn("Pine");
    Register(0,item);
}
void Last(){
    actor item;
    item=Spawn("Tree");
    Register(1,item);
    item=Spawn("Tree");
    Register(1,item);
}
"""
rows = [("models[i0][i1]", "actor", [("i0", "2"), ("i1", "4")]),
        ("counts[i0]", "int", [("i0", "2")])]
lifecycle = Lifecycle()
module, owners = observe_batches({"local": source}, "", "", ScriptState(rows=rows), lifecycle)
assert "models[][]" in owners and not index(module)["errors"]
for extra in ("void F(){counts[0]=1;}", "void F(){counts[0]+=1;}"):
    files={"local":source,"other":extra}
    assert observe_batches(files,"","",ScriptState(rows=rows),Lifecycle())==("",{})
    assert files["local"]==source
prefix = lifecycle.capture[0].split("IO(")[0]
body = module.replace(prefix, "batch").replace("int[2] batchLive;", "let batchLive=[0,0];")
body = re.sub(r"(?m)^(?:int|bool|void) (\w+)\(",r"function \1(",body)
body = re.sub(r"(?m)^    (?:int|string|bool) ", "    let ",body)
body = re.sub(r"\b(?:int|bool) (?=\w+[,\)])","",body)
vm=quickjs.Context()
vm.eval("""
let models=[["pine"],["tree","tree"]],counts=[1,2],batchRecipe=[[1],[2]];
let bank={},error="",destroyed=0;
const IntToString=String;
function ActorSend(a,m){if(m==="Destroy")destroyed++;}
function DataTableSetString(_,k,v){error=k;}
function UMS_LoadInt(key){return bank[key]||0;}
function UMS_SaveInt(key,val){bank[key]=val;}
function First(){models[0][counts[0]++]="pine";}
function Last(){models[1][counts[1]++]="tree";models[1][counts[1]++]="tree";}
"""+body)
vm.eval('batchIO(true);batchPrepare();bank["batch1_0"]=1;batchIO(false);')
assert vm.eval('destroyed===0 && error==="UMS.VerifyError" && counts[0]===1 && counts[1]===2')
vm.eval('error="";bank["batch1_0"]=2;counts[1]=1;batchIO(false);')
assert vm.eval('destroyed===0 && error==="UMS.VerifyError"')
vm.eval('error="";counts[1]=2;batchLive[1]=5;batchIO(false);')
assert vm.eval('destroyed===0 && error==="UMS.VerifyError"')
vm.eval('error="";batchLive[1]=2;for(let i=0;i<100;i++){batchPrepare();batchIO(false);}')
assert vm.eval('!error && destroyed===300 && counts[0]===1 && counts[1]===2 && models[0][0]==="pine"')
vm.eval('bank={};batchRecipe[1][0]=42;batchIO(true);')
assert vm.eval('error==="UMS.Block" && !Object.keys(bank).length')
print("PASS batch preflight before any write, late corruption, size mismatch, live bounds and 100 rollbacks")
