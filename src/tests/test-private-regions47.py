"""Exercise Recovery global shape proof, emission and bank geometry readback."""
from pathlib import Path
import xml.etree.ElementTree as ET
import re
import quickjs

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

source="""
struct Grid { region[4] lv_area; };
Grid[2] gv_grid;
region gv_ring;
void Make(int i,int p) {
    gv_grid[i].lv_area[p]=RegionRect(Next(),2.0,12.0,8.0);
    gv_ring=RegionCircle(Point(2,2),1.25);
    if (gv_grid[i].lv_area[p]!=null) { RegionContainsPoint(gv_grid[i].lv_area[p],Point(1,1)); }
    RegionGetCenter(gv_ring);
}
"""
root=ET.fromstring("<TriggerData/>")
def state(extra="",main=""):
    return scan_scripts(root,main,{"hud":source+extra})

rectangle="gv_grid[].lv_area[]"
facts=state()
assert facts.private_shapes=={rectangle:"RegionRect","gv_ring":"RegionCircle"},facts.private_shapes
for unsafe in ("Leak(gv_grid[0]);","gv_grid[0]=other;","gv_grid[0].lv_area[2]=RegionCircle(Point(0,0),1);",
               "RegionAddRegion(gv_grid[1].lv_area[0],gv_ring);","region x=gv_grid[1].lv_area[0];",
               "TriggerAddEventUnitRegion(t,null,gv_grid[1].lv_area[0],true);","Grid[1] gv_grid;"):
    assert rectangle not in state("void Unsafe(){"+unsafe+"}").private_shapes,unsafe
assert rectangle not in state(main="void F(){Leak(gv_grid[0]);}").private_shapes
code,report=generate("",[],[],expanded=True,scripts=facts)
assert "Next()" not in code
assert "UMSF47_SaveShape(k,gv_grid[i0].lv_area[i1],false)" in code,report
assert "gv_ring=UMSF47_RebuildShape(k,true,gv_ring)" in code
assert "UMSF47_ValidShape(k,false)" in code
assert not index(code)["errors"],index(code)["errors"][:2]
print("PASS AST private global circles and nested rectangles reject aliases, mixed writers, registration and cross-file escapes")

runtime=code[code.index("void UMSF47_SaveShape"):code.index("\n}",code.index("region UMSF47_RebuildShape"))+2]
vm=quickjs.Context()
vm.eval("""
let bank=new Map(),errors=[],shift=0;
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_SavePoint(k,p){bank.set(k,p.slice())}
function UMS_LoadPoint(k){return bank.get(k)||null}
function DataTableSetString(_,k,v){errors.push([k,v])}
function Point(x,y){return [x,y]}
function PointGetX(p){return p[0]}
function PointGetY(p){return p[1]}
function RegionRect(a,b,c,d){return [[a+shift,b],[c,d]]}
function RegionCircle([x,y],r){return RegionRect(x-r,y-r,x+r,y+r)}
function RegionGetBoundsMin(area){return area[0]}
function RegionGetBoundsMax(area){return area[1]}
""")
functions=re.sub(r"^(?:bool|void|region) (\w+)\(([^)]*)\)",lambda m:
                 "function "+m[1]+"("+re.sub(r"\b(?:point|string|region|bool) ","",m[2])+")",runtime,flags=re.M)
vm.eval(re.sub(r"^(\s+)(?:region|point|fixed|int) ",r"\1let ",functions,flags=re.M))
vm.eval("""
for(let i=1;i<=100;i++) {
 let original=i%2?RegionCircle(Point(i,2),1.25):RegionRect(-1,i,14,i+9);
 let flag=!!(i%2);
 UMSF47_SaveShape("a",original,flag);
 let recreated=UMSF47_RebuildShape("a",flag,null);
 if(JSON.stringify(recreated)!==JSON.stringify(original)||recreated===original)throw Error("geometry changed");
 if(UMSF47_ValidShape("a",!flag))throw Error("wrong kind");
 UMSF47_SaveShape("a",null,flag);
 if(UMSF47_RebuildShape("a",flag,original)!==null)throw Error("future area retained");
}
if(errors.length)throw Error("unexpected verification failure");
let original=RegionRect(1,2,3,4);
UMSF47_SaveShape("a",original,false);
shift=1;
if(UMSF47_RebuildShape("a",false,original)!==original||errors.length!==1)throw Error("unchecked geometry");
bank.delete("aH");
if(UMSF47_ValidShape("a",false))throw Error("missing upper bound");
""")
print("PASS generated region codecs x100, fresh session, null rollback, kind, missing point and readback mismatch")

helpers="""
point Lower(region a) { return RegionGetBoundsMin(a); }
point Propagate(int player,region a) { return Lower(a); }
void Inspect(){
    Propagate(1,gv_ring);
    UnitCount(null,1,gv_ring,filter,0);
    UnitGroup(null,2,gv_grid[1].lv_area[1],filter,0);
    libNtve_gf_UnitInRegion(u,gv_ring);
}
"""
assert state(helpers).private_shapes==facts.private_shapes
for unsafe in ("RegionAttachToUnit(a,u,pt);", "Escape(a);", "RegionAddRegion(a,other);", "other=a;"):
    assert "gv_ring" not in state(helpers.replace("return RegionGetBoundsMin(a);",unsafe+"return null;")).private_shapes
assert "gv_ring" not in state(helpers.replace("null,1,gv_ring","gv_ring,1,null")).private_shapes
assert "gv_ring" not in state(helpers, "void UnitCount(string name,int p,region a,int f,int max){Escape(a);}").private_shapes
print("PASS private regions require a complete transitive argument proof across helper calls and native queries")

attach="void Attach(){RegionAttachToUnit(gv_ring,UnitLastCreated(),Point(0.0,1.0));}"
moving=state(attach)
assert moving.private_shapes["gv_ring"]=="RegionCircleAttached"
for danger in ("RegionGetOffset(gv_ring);","RegionSetOffset(gv_ring,null);","Leak(gv_ring);",
               "TriggerAddEventUnitRegion(t,null,gv_ring,true);"):
    assert "gv_ring" not in state(attach+"void Other(){"+danger+"}").private_shapes,danger
assert "gv_ring" not in state(attach+"void RegionAttachToUnit(region r,unit u,point p){}").private_shapes
generated,_=generate("",[],[],expanded=True,scripts=moving)
assert not index(generated)["errors"],index(generated)["errors"][:3]
assert "UMSF47_SaveAttachedShape(k,gv_ring,true)" in generated
assert "gv_ring=UMSF47_RebuildAttachedShape(k,true,gv_ring)" in generated
assert "UMSF47_ValidAttachedShape(k,true)" in generated
body=generated[generated.index("void UMSF47_SaveAttachedShape"):generated.index("\n}",generated.index("region UMSF47_RebuildAttachedShape"))+2]
values=Path("mod/Values.galaxy").read_text("utf-8-sig")
start=values.index("void UMS_RegionState")
body+="\n"+values[start:values.index("\n}",start)+2]
body=re.sub(r"^(?:bool|void|region) (\w+)\(([^)]*)\)",lambda m:
            "function "+m[1]+"("+re.sub(r"\b(?:point|string|region|bool) ","",m[2])+")",body,flags=re.M)
vm.eval(re.sub(r"^(\s+)(?:region|point|fixed|int|unit|string) ",r"\1let ",body,flags=re.M))
vm.eval("""
shift=0; errors=[]; bank.clear();
UMS_SaveInt=(k,v)=>bank.set("I"+k,v);
UMS_LoadInt=k=>bank.get("I"+k)||0;
let host,ums_src,ums_sec;
function RegionGetAttachUnit(r){return r.unit||null}
function RegionGetCenter(r){return r.center||[(r[0][0]+r[1][0])/2,(r[0][1]+r[1][1])/2]}
function RegionAttachToUnit(r,u,p){r.unit=u;r.center=[u.x+p[0],u.y+p[1]]}
function UnitGetPosition(u){return [u.x,u.y]}
function UnitIsValid(u){return !!u}
function UnitIsAlive(u){return u.live}
function ums_uid(u){return u.id}
function ums_ref(i){return host.id===i?host:null}
function ums_put(k,v){bank.set(k,v)}
function ums_int(k){return Number(bank.get(k))}
function ums_num(i){return String(i)}
function UMSX_BankKeyExists(s,t,k){return bank.has(k[0]==="P"?k.slice(1):k)}
function libA55E0401_gf_GuiGet(k){return String(bank.get(k)??"")}
function libA55E0401_gf_GuiInt(k){return 3}
const StringToInt=Number,IntToString=String;
for(let i=1;i<=100;i++){
 let a=RegionCircle([2,5],1);
 a.unit={id:3,x:1,y:2,live:true};
 UMSF47_SaveAttachedShape("m",a,true);
 host={id:3,x:i,y:6,live:true};
 let b=UMSF47_RebuildAttachedShape("m",true,a);
 if(b===a||b.unit!==host||b.center[0]!==i+1||b.center[1]!==9)throw Error("host remap");
 for(let bad of ["0","4","03",""]){
   bank.set("regionHostmA",bad);
   if(UMSF47_ValidAttachedShape("m",true))throw Error("bad host");
 }
 UMSF47_SaveAttachedShape("m",RegionCircle([2,5],1),true);
 if(UMSF47_RebuildAttachedShape("m",true,b).unit)throw Error("stale host");
 UMSF47_SaveAttachedShape("m",null,true);
 if(UMSF47_RebuildAttachedShape("m",true,b)!==null)throw Error("stale area");
}
if(errors.length)throw Error(JSON.stringify(errors[0]));
""")
print("PASS attached private regions x100 use remapped hosts and local offsets, reject corrupt IDs and clear future bindings")


compound = """
struct Terrain { region area; };
Terrain gv_terrain;
void Make() {gv_terrain.area=RegionCircle(Point(2,2),1.25);}
void Extend() {RegionAddRegion(gv_terrain.area,RegionRect(2,2,5,6));}
void Read() {RegionContainsPoint(gv_terrain.area,Point(1,1));}
"""
def shapes(text):
    return scan_scripts(root,"",{"terrain":text})

script,log=generate("",[],[],expanded=True,scripts=shapes(compound))
assert "Supported\tregion\tgv_terrain.area\tPrivate Union49:" in log, log
assert not index(script)["errors"]
for item in ("Leak(gv_terrain);", "Leak(gv_terrain.area);",
             "TriggerAddEventUnitRegion(gt,null,gv_terrain.area,true);",
             "RegionAddRegion(gv_terrain.area,RegionRect(3,3,7,9));",
             "RegionRandomPoint(gv_terrain.area);","RegionAttachToUnit(gv_terrain.area,u,pointA);"):
    assert not shapes(compound+"void Other(){"+item+"}").private_shapes,item
for changed in ("2,2,3,3","2,2,5,Next()"):
    assert not shapes(compound.replace("2,2,5,6",changed)).private_shapes

start=script.index("region UMSF49_Union")
union=script[start:script.index("\n}",start)+2]
name=union.split("(")[0].split()[1]
assert f"gv_terrain.area={name}(k,gv_terrain.area)" in script
vm.eval(re.sub(r"^(\s+)(?:region|point) ",r"\1let ",union.replace("region "+name+"(string k,region current)",
    "function loadUnion(k,current)"),flags=re.M))
vm.eval("""
shift=0; errors=[]; bank.clear();
function RegionAddRegion(a,b){
    for(let i=0;i<2;i++){
        a[0][i]=Math.min(a[0][i],b[0][i]);
        a[1][i]=Math.max(a[1][i],b[1][i]);
    }
    a.extension=b;
}
for(let t=0;t<100;t++){
    let area=RegionCircle(Point(2,2),1.25);
    UMSF47_SaveShape("a",area,false);
    RegionAddRegion(area,RegionRect(2,2,5,6));
    UMSF47_SaveShape("b",area,false);
    let initial=loadUnion("a",area);
    if(initial.extension || initial[1][0]!=3.25) throw Error("future geometry");
    RegionAddRegion(initial,RegionRect(2,2,5,6));
    let full=loadUnion("b",null);
    if(!full.extension || full[1][1]!=6 || full.extension[0][0]!=2) throw Error("lost union");
}
if(errors.length)throw Error("unexpected mismatch");
bank.set("bH",[5,7]);
if(loadUnion("b",null)!==null || errors.length!=1)throw Error("invalid union accepted");
""")
print("PASS immutable region union x100 before and after extension, invalid geometry rejected")
