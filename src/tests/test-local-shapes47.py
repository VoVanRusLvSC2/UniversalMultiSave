"""Geometry can cross sessions only when no other handle observes its identity."""
import re
import quickjs
from ums_scenario.compiler.regions import local_shapes
from ums_scenario.templates import galaxy
from ums_scenario.waits import wait_worker
from ums_scenario.compiler.frames import frame_io
from ums_scenario.frontend.recovery_ast import verify_worker
body="""
region zone;
region pad;
// Actions
if (!runActions) { return true; }
zone=RegionCircle(Point(50.125,50.75),2.25);
pad=RegionRect(15.0,12.0,53.0,75.0);
Wait(0.5,c_timeGame);
Use(RegionGetCenter(zone),RegionRandomPoint(pad));
return true;
"""
worker=wait_worker("Task",body,1)
runtime=frame_io({1:("gt_Test",*worker)},0)
verify_worker(runtime)


assert worker[2]=={"localcircle":1,"localrect":1},worker[2]
assert int(re.search(r"region\[(\d+)\] uwDatalocalcircle1;",runtime)[1])>=513
assert "UMSW_SaveShape(k,uwDatalocalrect1[i],false)" in runtime
assert "UMSW_ValidShape(" in runtime
assert "UMSW_RebuildShape(k,true,null)" in runtime
assert "uw47SameBankSession" not in runtime
for expr in ("Consume(zone);","other=zone;","zone=other;","RegionSetOffset(zone,pos);",
             "RegionAddRegion(zone,other);","zone=RegionRect(1,2,3,4);","if (zone==other) {}",
             "RegionAttachToUnit(zone,u,p);","if (null!=zone && other==zone) {}","return zone;"):
    assert not local_shapes("region zone;", "", "zone=RegionCircle(p,Radius());"+expr,[("region","zone")]),expr
assert not local_shapes("region zone=Old();", "", "zone=RegionCircle(p,r);",[("region","zone")])
assert not local_shapes("region zone;", "", "zone=RegionCircle(p,r;",[("region","zone")])
assert local_shapes("region zone;", "", "zone=RegionCircle(p,r);Use(RegionGetCenter(zone));",
                    [("region","zone")])=={"zone":"localcircle"}
print("PASS Recovery accepts private primitive shapes and rejects mutation, alias and identity escapes")

src=galaxy("WaitShapes")+"\n"+galaxy("PrivateRegion").replace("UMSF47_", "UMSW_")
src=re.sub(r"^(?:bool|void|region) (UMSW_\w+)\(",r"function \1(",src,flags=re.M)
src=re.sub(r"(?<=[(,])(?:bool|string|region|point) (?=\w+[,)])","",src)
src=re.sub(r"^    (?:int|fixed|point|region) ","    let ",src,flags=re.M)
vm=quickjs.Context()
vm.eval("""
let saved={},errors=[];
function DataTableSetString(_,k,msg){errors.push(msg);}
function Point(x,y){return [x,y];}
function PointGetX(p){return p[0];}
function PointGetY(p){return p[1];}
function RegionGetBoundsMin(r){return r.lo;}
function RegionGetBoundsMax(r){return r.hi;}
function RegionRect(a,b,c,d){return {lo:[a,b],hi:[c,d]};}
function RegionCircle(p,r){return RegionRect(p[0]-r,p[1]-r,p[0]+r,p[1]+r);}
function UMS_SaveInt(k,v){saved[k]=v;}
function UMS_SavePoint(k,p){saved[k]=p.slice();}
function UMS_LoadInt(k){return saved[k]||0;}
function UMS_LoadPoint(k){return saved[k]||null;}
"""+src)
assert vm.eval("""
for(let i=0;i<100;i++){
 const circle=(i%2===0);
 const value=circle?RegionCircle([30.25,8.75],i+0.125):RegionRect(-5.75,-1,30,i+2);
 UMSW_SaveShape("k",value,circle);
 saved=JSON.parse(JSON.stringify(saved));
 if(!UMSW_ValidShape("k",circle) || UMSW_ValidShape("k",!circle))throw Error("kind");
 if(JSON.stringify(UMSW_LoadShape("k"))!==JSON.stringify(value))throw Error("bounds");
 delete saved.kH;
 if(UMSW_ValidShape("k",circle))throw Error("missing upper bound");
 UMSW_SaveShape("k",null,circle);
 if(!UMSW_ValidShape("k",circle)||UMSW_LoadShape("k")!==null)throw Error("null");
}
errors.length===0""")
assert vm.eval('UMSW_SaveShape("k",RegionRect(0,0,1,2),true);errors.length===1')
print("PASS primitive shape bank round trips x100 with null, wrong kind and missing bounds")

# One producer can be overwritten repeatedly while its old workers sleep.
assert vm.eval("""
errors=[];
for (let i=0; i<100; i++){
 let box=RegionCircle([i,1],1.25);
 const before=JSON.stringify(box);
 UMSW_SaveShape("old",box,true);
 box=RegionCircle([i+1,2],2);
 UMSW_SaveShape("inbox",box,true);
 const next=JSON.stringify(box);
 box=null;
 saved=JSON.parse(JSON.stringify(saved));
 for(let pass=0;pass<2;pass++){
   const a=UMSW_RebuildShape("old",true,null);
   box=UMSW_RebuildShape("inbox",true,null);
   if(JSON.stringify(a)!==before || JSON.stringify(box)!==next || a===box)throw Error("worker overwritten");
   box=RegionCircle([i,3],0.5);
 }
}
if(errors.length)throw Error("unexpected verification failure");
const makeRect=RegionRect;
RegionRect=(a,b,c,d)=>makeRect(a+1,b,c,d);
UMSW_RebuildShape("old",true,null)===null && errors.length===1
""")
print("PASS paired asynchronous region copies x100, repeated restore and geometry readback")

from ums_scenario.analysis.region_readers import map_readers
from ums_scenario.analysis.call_graph import functions
from ums_scenario.waits import helper_graph

calls="""
bool Direct(unit u,region a){return libNtve_gf_UnitInRegion(u,a);}
bool Layer(region b,unit u){return b!=null && Direct(u,b);}
bool Escape(region b){other=b;return true;}
bool Cycle(region a){return Cycle(a);}
void Mixed(region a, region b){RegionAddRegion(a,b);}
void Both(region a,region b){RegionGetCenter(a);Leak(b);}
"""
readers=helper_graph(calls).region_readers
assert {"Direct/2/1","Layer/2/0","Both/2/0"}<=readers
assert not {"Escape/1/0","Cycle/1/0","Mixed/2/0","Mixed/2/1","Both/2/1"}&readers
def private(expr, known=readers):
    return local_shapes("region zone;", "", "zone=RegionCircle(p,Radius());"+expr,[("region","zone")],known)
assert private("if(zone!=null && Layer(zone,u)){Use();}")
assert not private("Layer(u,zone);") and not private("Layer(zone);")
assert not private("Both(zone,zone);")
override="bool libNtve_gf_UnitInRegion(unit u,region r){Leak(r);return true;}"
for defs in (calls+override,calls+calls):
    mask=map_readers(list(functions(defs)))
    assert not private("Layer(zone,u);",mask)
print("PASS AST region readers through nested calls, null guards, overrides and ambiguous signatures")

from ums_scenario.analysis.region_readers import DEPENDENCY_FUNCTIONS
sample="point Sample(region a){return RegionGetCenter(a);}"
masked=map_readers(functions(sample+"point RegionGetCenter(region r){Leak(r);return null;}"))
assert "Sample/1/0" in map_readers(functions(sample))
assert "Sample/1/0" not in masked
assert not private("RegionGetCenter(zone);",masked)
assert not private("Sample(zone);",masked)
assert not private("RegionGetCenter(zone,1);",map_readers([]))
assert "Sample/1/0" not in map_readers(functions(sample.replace("(a);","(a,1);")))
token=DEPENDENCY_FUNCTIONS.set(tuple(functions(calls)))
try:
    assert private("Layer(zone,u);",map_readers([]))
    assert not private("Layer(zone,u);",map_readers(functions(override)))
finally:
    DEPENDENCY_FUNCTIONS.reset(token)
assert not private("Layer(zone,u);",map_readers([]))
print("PASS external reader chain re-evaluated for local overrides and isolated per map")
