"""An extra shape does not imply the listener was registered exactly once."""
from pathlib import Path
from xml.etree import ElementTree
import quickjs
from region_receipts50 import with_observer
import re
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.region_observers import observe
from ums_scenario.compiler.union_listeners import render
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.presentation import binding_key

source="""struct Stage { region area; }; Stage gv_s;
trigger gt_test;
bool Check(bool a,bool b){return true;}
void InitGlobals(){gv_s.area=RegionRect(1,2,3,4);}
void InitMap(){InitGlobals(); gt_test=TriggerCreate("Check"); TriggerEnable(gt_test,false);}
void Start(){
    RegionAddRegion(gv_s.area,RegionRect(1,2,5,6));
    TriggerAddEventUnitRegion(gt_test,null,gv_s.area,false);
}
"""

def scan(text):
    return scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"), "",{Path("zones.galaxy"):text})

scripts = scan(source)
assert scripts.union_candidates, scripts.startup_regions
wait_keys = tuple(scripts.startup_regions)
changed = observe(source,{},scripts)
assert wait_keys and wait_keys == scripts.startup_regions
assert scripts.union_events, changed
duplicate={Path("other.galaxy"):source}
assert observe(source,duplicate,scripts)==source
assert not scripts.union_events
assert observe(source,{},scripts)==changed
assert scripts.union_events
code,report=generate("",[],[],expanded=True,scripts=scripts)
assert "UnionListener50\tgv_s.area\tgt_test\tCheck" in report
assert not index(code)["errors"]
from ums_scenario.compiler.regions import region_codes
for path, _, number in region_codes(scripts.region_ids, wait_keys):
    assert f"if (key=={number}) {{ return {path}; }}" in code
print("PASS exclusive listener with repeatable region extension")

for extra in ("Alias(EventUnitRegion());","Other(gv_s.area);", "TriggerDestroy(gt_test);", "Alias(gt_test);",
              "gv_s.area=null;", "RegionAddRegion(gv_s.area,RegionRect(2,3,7,9));",
              "TriggerAddEventUnitRegion(gt_test,null,gv_s.area,false);"):
    assert not scan(source+"void Alter(){"+extra+"}").union_candidates, extra
for bad in (source.replace("1,2,5,6","1,2,Pick(),6"),source.replace("gt_test,null","gt_test,who"),
            source.replace("    TriggerAddEvent","    Wait(1,c_timeGame);TriggerAddEvent")):
    assert not scan(bad).union_candidates

key=binding_key("gv_s.area","region")
body=render("gv_s.area",scripts.union_events["gv_s.area"])
body=body.replace("bool UMSU50_IO"+key+"(int phase)", "function io(phase)")
body=re.sub(r"(?m)^    (string|int|point|region|trigger) ","    let ",body)
ctx=quickjs.Context()
ctx.eval(with_observer("""
let events=[],store={},saved,fail=false,active=0,gt_test={callback:"Check"};
let gv_s={area:[1,2,3,4]};
const set=(_,k,v)=>store[k]=v,get=(_,k)=>store[k],DataTableValueExists=(_,k)=>k in store;
const DataTableSetInt=set,DataTableSetRegion=set,DataTableSetTrigger=set,DataTableSetBool=set;
const DataTableGetInt=get,DataTableGetRegion=get,DataTableGetTrigger=get,DataTableGetBool=get;
const DataTableValueRemove=(_,k)=>delete store[k];
const TriggerCreate=callback=>fail?null:{callback},TriggerEnable=()=>{},TriggerGetFunction=t=>t.callback;
const TriggerDestroy=t=>events=events.filter(e=>e[0]!==t),TriggerActiveCount=()=>active;
const TriggerAddEventUnitRegion=(t,u,r,b)=>events.push([t,r,b]);
const RegionRect=(...args)=>args,RegionGetAttachUnit=()=>null;
const RegionGetBoundsMin=r=>r.slice(0,2),RegionGetBoundsMax=r=>r.slice(2);
const RegionAddRegion=(a,b)=>{a[2]=b[2];a[3]=b[3];};
const PointGetX=p=>p[0],PointGetY=p=>p[1],IntToString=String,StringToInt=s=>Number(s)|0;
const UMS_LoadString=()=>saved,UMS_SaveString=(k,v)=>saved=v;
function start(){"""+changed.split("void Start(){")[1]+body+"""
function check(n){
    if(events.length!==n || events.some(e=>e[0]!==gt_test||e[1]!==gv_s.area||e[2]!==false))throw Error("alias");
    if(gv_s.area[2]!== (n?5:3))throw Error("shape");
}
for(let i=0;i<100;i++){
    const n=i%4;
    for(let j=0;j<n;j++)start();
    if(!io(0)||saved!==String(n))throw Error("capture");
    start();check(n+1);
    const old=gt_test;
    fail=true;
    if(io(2)||old!==gt_test)throw Error("factory failure");
    fail=false;active=1;
    if(io(2)||old!==gt_test)throw Error("active listener");
    active=0;
    for(const bad of ["","-1","1.2","012","65536","NaN"]){
        saved=bad;
        if(io(1)||io(2))throw Error("invalid count");
    }
    saved=String(n);
    if(!io(1)||!io(2)||!io(3))throw Error("load");
    check(n);
    const same=gt_test;
    if(!io(2)||gt_test!==same)throw Error("redundant allocation");
    saved="0";
    if(!io(2)||!io(3))throw Error("clear");
    check(0);
    saved=String(n);
    if(!io(2)||!io(3))throw Error("new session");
    check(n);
    saved="0";io(2);
}
"""))
print("PASS repeated union x100, same geometry at different counts, fresh session and failed allocation")

from ums_scenario.verification.union_listeners import verify
def packed(src):
    from ums_scenario.presentation import index_table_names
    return index_table_names(src).replace("TriggerAddEventUnitRegion(","UMSX_TriggerAddEventUnitRegion(").replace("TriggerDestroy(","UMSX_TriggerDestroy(")

assert verify([packed(code),packed(changed)],report.splitlines())==1
for bad in (packed(changed).replace("area,false","area,true"),
            packed(changed).replace("1,2,5,6","1,3,5,6"),"",packed(changed)*2):
    try:
        verify([packed(code),bad],report.splitlines())
    except ValueError:
        continue
    raise AssertionError("altered foreground")
print("PASS packed union listener and foreground mutation checks")
