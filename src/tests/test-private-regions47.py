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
