"""Foreground and replay must register the same ordered region identities."""
from pathlib import Path
from xml.etree import ElementTree
import re
import quickjs
from region_receipts50 import with_observer

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.region_observers import observe
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.verification.region_batches import verify_batches, verify_observers

source="""struct Stage { bool first; region pad; };
Stage gv_stage;
trigger gt_Left;
trigger gt_Right;
bool Left(bool a,bool b){return true;}
bool Right(bool a,bool b){return true;}
void InitGlobals(){gv_stage.first=true;}
void InitMap(){
 InitGlobals();
 gt_Left=TriggerCreate("Left");
 gt_Right=TriggerCreate("Right");
}
void Start(){
    if (gv_stage.first == true) {
        gv_stage.pad = RegionRect(1.0,2.0,3.0,4.0);
        TriggerAddEventUnitRegion(gt_Left,null,gv_stage.pad,true);
        TriggerAddEventUnitRegion(gt_Right,null,gv_stage.pad,false);
        gv_stage.first = false;
    }
}
"""

def state():
    root=ElementTree.fromstring("<TriggerData><Root/></TriggerData>")
    return scan_scripts(root, "", {Path("zones.galaxy"):source})

s=state()
assert len(s.region_batches)==1
libs={Path("zones.galaxy"):source}
assert observe("",libs,s)==""
assert s.observed_batches=={1}
# Reusing the same inventory must replace proof, including a failed match.
changed_source=source.replace("pad,false","pad,true")
assert observe(changed_source,{},s)==changed_source
assert not s.observed_batches
assert observe(source,{},s)==libs[Path("zones.galaxy")]
assert s.observed_batches=={1}
instrumented=next(iter(libs.values()))
assert observe(source,{},state())==instrumented
assert observe(source,{Path("more.galaxy"):source},state())==source
for bad in (source.replace("pad,false","pad,true"), source+"void F(){DataTableClear(true);}"):
    assert observe(bad,{},state())==bad

code,report=generate("",[],[],expanded=True,scripts=s)
rows=report.splitlines()
stream=list(tokens(code))
verify_batches(stream,pairs(stream),rows)
def pack(text):
    return text.replace("TriggerAddEventUnitRegion(","UMSX_TriggerAddEventUnitRegion(")
original,replay=map(pack,(instrumented,code))
assert verify_observers([original,replay],rows)==2
assert verify_observers([original+replay],rows)==2
for changed in ("",original+original,original.replace("pad,true","pad,false"),
                original.replace("gt_Left,null","gt_Right,null"),original.replace(".2.E",".1.E"),
                original.replace("UMSX_Trigger","Trigger")):
    try:
        verify_observers([changed,replay],rows)
    except ValueError:
        continue
    raise AssertionError(changed[:90])
print("PASS ordered registration verification across includes and extracted workers")

body=code.split("bool UMSB49_IO1(int phase) {",1)[1].split("\n    return true;\n}",1)[0]+"\n    return true;"
body=re.sub(r"(?m)^    (bool|trigger|region|point|string) ","    let ",body)
ctx=quickjs.Context()
ctx.eval(with_observer("""
let db={},want=false,events=[],gt_Left={name:"Left"},gt_Right={name:"Right"};
let gv_stage={first:true,pad:null};
const set=(_,k,v)=>db[k]=v,get=(_,k)=>db[k],DataTableValueExists=(_,k)=>k in db;
const DataTableSetInt=set,DataTableSetRegion=set,DataTableSetTrigger=set,DataTableSetBool=set;
const DataTableGetInt=get,DataTableGetRegion=get,DataTableGetTrigger=get,DataTableGetBool=get;
const DataTableValueRemove=(_,k)=>delete db[k];
const TriggerCreate=name=>({name,enabled:true}),TriggerEnable=(t,on)=>{t.enabled=on;},TriggerGetFunction=t=>t.name;
const TriggerIsEnabled=t=>t.enabled;
const TriggerDestroy=t=>events=events.filter(e=>e[0]!==t),TriggerActiveCount=()=>0;
const TriggerAddEventUnitRegion=(t,u,r,b)=>events.push([t,r,b]);
const RegionRect=(...args)=>args,RegionGetAttachUnit=()=>null;
const RegionGetBoundsMin=r=>r.slice(0,2),RegionGetBoundsMax=r=>r.slice(2);
const PointGetX=p=>p[0],PointGetY=p=>p[1],FixedToString=(v,n)=>v.toFixed(n);
const UMS_LoadBool=()=>want,UMS_LoadInt=()=>want?1:2147483647;
const libA55E0401_gf_GuiGet=()=>want?"1":"0";
let bounds;
const UMS_SaveString=(k,v)=>bounds=v,UMS_LoadString=()=>bounds;
function io(phase){"""+body+"""}
function start(){"""+instrumented.split("void Start(){")[1]+"""
start();
for(let i=0;i<100;i++){
    if(!io(0)||!io(1)||!io(2)||!io(3)||events.length!==2)throw Error("publish");
    for(const [suffix,broken] of [["",3],[".1.T",gt_Right],[".2.R",[1,2,3,4]],[".2.E",true]]){
        let key="UMS.listen50.1"+suffix,original=db[key];
        db[key]=broken;
        if(io(0)||io(2)||io(3))throw Error("accepted wrong registration "+key);
        delete db[key];
        if(io(3))throw Error("accepted missing registration "+key);
        db[key]=original;
    }
    for(const suffix of ["Owner","Enter","Shape","Many"]){
        const key="UMS.eventRegion.Left"+suffix, original=db[key];
        delete db[key];
        if(io(0)||io(3))throw Error("missing mod observation "+key);
        db[key]=original;
    }
    want=true;
    if(!io(1)||!io(2)||!io(3)||events.length||Object.keys(db).some(key=>key.startsWith("UMS.listen50.")))throw Error("release");
    want=false;
    if(i%2) start();
    else if(!io(1)||!io(2))throw Error("replay");
}
"""))
print("PASS foreground and replay x100, same-bounds replacement, stale callback and direction")
