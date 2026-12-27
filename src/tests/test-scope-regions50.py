"""A mutable collection of immutable region choices across save and load."""
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate

code="""
struct Slot { region area; };
Slot[2][3] gv_slots;
void Add(int i, int j, region r){ gv_slots[i][j].area=r; }
void InitMap(){
 Add(0,0,RegionFromId(7));
 Add(0,1,RegionFromId(8));
 Add(1,1,RegionFromId(10));
 Add(1,2,RegionEntireMap());
 Add(0,2,null);
}
bool Contains(unit u,int i,int j){return libNtve_gf_UnitInRegion(u,gv_slots[i][j].area);}
"""

with TemporaryDirectory() as tmp:
    path=Path(tmp)
    (path/"Regions").write_text('<Regions><region id="7"/><region id="8"/><region id="9"/><region id="10"/></Regions>')
    def discover(text,extra=None):
        return scan_scripts(ET.fromstring("<TriggerData/>"),text,extra or {},path)
    state=discover(code)
    assert state.scope_regions=={"gv_slots[][].area":(7,8,10)},state.scope_regions
    output,report=generate(code,[],[],expanded=True,scripts=state)
    name="gv_slots[i0][i1].area"
    assert f"Supported\tregion\t{name}\tRead-only map scope" in report,report
    for alt in (
        code.replace("RegionFromId(7)","RegionFromId(99)"),
        code.replace("RegionFromId(7)","RegionFromName(\"Foreign\")"),
        code.replace("RegionFromId(7)","External()"),
        code.replace("area=r;","area=r; Store(r);"),
        code.replace("area=r;","area=r; r=External();"),
        code+'void Leak(){Register("Add");}',
        code+'void Alias(){if(gv_slots[0][0].area==gv_slots[1][1].area){return;}}',
        code+'void Escape(){Store(gv_slots[1][0].area);}',
        code+'void Move(){RegionSetCenter(gv_slots[0][1].area,Point(1,1));}',
        code+'void Change(){gv_slots[1][0]=Other();}',
        code+'void Change(){gv_slots[1][0].area=RegionCircle(Point(1,1),2);}',
        code+'region RegionEntireMap(){return null;}',
    ):
        result=discover(alt)
        assert not result.scope_regions and not result.placed_origins,alt
    for extra in ('void Read(){Store(gv_slots[0][1].area);}',
                  'region RegionEntireMap(){return null;}',
                  'void Other(){Add(0,0,null);}',
                  'bool libNtve_gf_UnitInRegion(unit u,region a){Store(a); return true;}'):
        assert not discover(code,{"Side.galaxy":extra}).scope_regions,extra

from ums_scenario.verification.scope_areas import verify_scopes
from ums_scenario.parser.lexer import tokens,pairs
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.compiler.scope_areas import render
from ums_scenario.presentation import binding_key
import quickjs
import re

def verify(src, rows=report):
    stream=list(tokens(src))
    verify_scopes(stream,pairs(stream),rows.splitlines())

assert not index(output)["errors"]
verify(output)
for bad in ("i1<3","code<=10","code==-1", "PointGetY(a)","UMSF50_ScopeSave",
            "UMSF50_ScopeCheck", "UMSF50_ScopeLoad","UMSF50_ScopeKey"):
    assert bad in output
    try:
        verify(output.replace(bad,bad+"8"))
    except ValueError:
        pass
    else:
        raise AssertionError(bad)
try:
    verify(output,report.replace("ScopeRegion50","Missing"))
except ValueError:
    pass
else:
    raise AssertionError("Manifest dropped")

vm=quickjs.Context()
vm.eval("""
let bank={},pos={},errors=[],world,forget=false,swap=false;
function region(lo=0){return {lo:[lo,0],hi:[128,128]}}
function reset(){world={9:region(3),10:region(4),11:region(5),12:region(6)}}
function RegionEntireMap(){return forget? null:region()}
function RegionGetAttachUnit(r){return r.unit||null}
function RegionGetBoundsMin(r){return r.lo}
function RegionGetBoundsMax(r){return r.hi}
function PointGetX(p){return p[0]}
function PointGetY(p){return p[1]}
function UMSF47_RegionKey(r){return r==null?1:Number(Object.keys(world).find(k=>world[k]===r)||0)}
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_RegionState(k,a,save){
 if(UMSF47_RegionKey(a)<2)throw "not placed";
 if(save) pos[k]=a.lo[0]; else a.lo[0]=pos[k];
}
function UMS47_regionValid(k){return bank[k]==1 || (world[bank[k]]!=null && k in pos)}
function UMS47_regionLoad(k,c){
 if(bank[k]==1)return null;
 let a=world[bank[k]];UMS_RegionState(k,a,false);
 return swap?world[10]:a;
}
function DataTableSetString(_,k,v){errors.push([k,v])}
""")
template=render(name,"7,8,10").replace(binding_key(name,"region"),"")
js=re.sub(r"^(?:bool|void|region|int) (\w+)\(([^)]*)\)",lambda m:
          "function "+m[1]+"("+re.sub(r"\b(?:point|string|region|bool|int) ","",m[2])+")",template,flags=re.M)
vm.eval(re.sub(r"^(\s+)(?:region|point|int) ",r"\1let ",js,flags=re.M))
vm.eval("""
reset();
const save=UMSF50_ScopeSave, check=UMSF50_ScopeCheck, load=UMSF50_ScopeLoad;
save("r",world[9]);save("all",RegionEntireMap());save("none",null);
for(let i=0;i<100;i++){
 reset();
 world[9].lo[0]=7;
 if(!check("r")||!check("all")||!check("none"))throw "preflight";
 if(load("none",world[9])!==null)throw "null";
 if(load("r",null)!==world[9]||world[9].lo[0]!==3)throw "placed";
 let all=load("all",world[10]);
 if(!all||all.lo[0]!==0||all.hi[0]!==128||errors.length)throw "scope";
 all.lo[0]=33;
}
if(check("missing"))throw "absent";
for(let n of [11,0,-2,13]){bank.invalid=n;if(check("invalid"))throw "wrong domain"}
forget=true;if(check("all"))throw "missing native";forget=false;
swap=true;load("r",null);swap=false;
save("outside",world[11]); save("shape",region(3));
if(errors.length!==3||bank.outside||bank.shape)throw "mismatch";
delete pos.r;if(check("r"))throw "missing position";
""")
print("PASS read-only whole-map lookup domains, exact nested routes, 100 fresh loads and corruptions")
