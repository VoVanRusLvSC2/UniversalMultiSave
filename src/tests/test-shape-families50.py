import re
import xml.etree.ElementTree as ET
import quickjs

from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate

source="""struct Layout { region[4] pool; region[3] current; };
Layout gv_table;
void Init(int i) {
    gv_table.pool[i]=RegionRect(Next(),0,10,20);
}
region Pick(int i) {
    if (i>=0) {return gv_table.pool[i];}
    return null;
}
void Tick(int i){
    region selected;
    selected=Pick(i);
    if (selected!=gv_table.current[1]) {
        gv_table.current[1]=selected;
    }
    Wait(0.125,c_timeGame);
}"""
root=ET.fromstring("<TriggerData/>")

def scan(code=source, extra=""):
    return scan_scripts(root,extra,{"hud":code})

facts=scan()
code,report=generate("",[],[],expanded=True,scripts=facts)

from ums_scenario.verification.shape_families import verify_families
from ums_scenario.parser.lexer import tokens, pairs

def verify(src, rows=report):
    stream=list(tokens(src))
    verify_families(stream,pairs(stream),rows.splitlines())

assert facts.shape_families==(("RegionRect",("gv_table.current[]","gv_table.pool[]")),)
assert report.count("Supported\tregion\t")==2 and not index(code)["errors"]
verify(code)
# Extracting a trigger alias removes a report row before the region fields.
# Both scope and family upgrades must find the original key after that edit.
from ums_scenario.templates import Lifecycle
dispatch = """
trigger[8] gv_tasks;
int used;
trigger gt_First;
trigger gt_Second;
void Add(trigger value){used+=1;gv_tasks[used]=value;}
void Begin(){Add(gt_First); Add(gt_Second); Add(null);}
"""
include = source.replace("pool;","pool; fixed[4] heights;").replace("current;", "current; int score;")
combined = scan(include, dispatch)
script, inventory = generate(dispatch, [], [], expanded=True, scripts=combined, lifecycle=Lifecycle())
assert "DispatchArray\ttrigger\tgv_tasks[i0]" in inventory
assert "Partial\tregion\tgv_table" not in inventory
for kind, key in (("region","pool[i0]"), ("region","current[i0]"), ("fixed","heights[i0]"), ("int","score")):
    assert inventory.count(f"Supported\t{kind}\tgv_table.{key}\t") == 1
    assert inventory.count(f"ScriptGlobal\t{kind}\tgv_table.{key}\t") == 1
verify(script, inventory)
from ums_scenario.compiler.regions import pending_verdicts
for invalid in ([], ["Partial\tregion\tf\tMissing"]*2):
    try:
        pending_verdicts(invalid, {"f"})
    except ValueError:
        pass
    else:
        raise AssertionError("ambiguous pending region")
from ums_scenario.verification.field_inventory import field_counts
for duplicate in ("Partial", "Supported"):
    try:
        field_counts(inventory.splitlines() + [duplicate+"\tregion\tgv_table.pool[i0]\tAnother claim"])
    except ValueError as exc:
        assert "Duplicate verdict for region gv_table.pool[i0]" in str(exc)
    else:
        raise AssertionError("contradictory claims published")
print("PASS region verdicts retain their neighbours after trigger alias extraction")

for broken in ("UMSF50_SaveArea(k,gv_table.pool", "UMSF50_LoadArea(k,gv_table.current",
               "UMSF50_CheckArea(k,0,4", "target-2", "first+2", "i0<4"):
    assert broken in code
    try:
        verify(code.replace(broken,broken+"9"))
    except ValueError:
        pass
    else:
        raise AssertionError(broken)
try:
    verify(code,report.replace("ShapeFamily50","Missing"))
except ValueError:
    pass
else:
    raise AssertionError("Manifest dropped")
for extra in ("Capture(gv_table);", "Store(gv_table.current[0]);", "Register(Pick(2));",
              "gv_table.current[2]=RegionCircle(Point(1,1),2);",
              "RegionAddRegion(gv_table.pool[1],gv_table.current[2]);",
              "gv_table.pool[2]=Other();","gv_table.current[2]=foreign;"):
    assert not scan(extra="void X(){"+extra+"}").shape_families,extra
for effect in ("Wait(1,c_timeGame);","Unknown();","Suspend();","TriggerExecute(t,false,true);"):
    body=source.replace("selected=Pick(i);","selected=Pick(i);"+effect)
    assert not scan(body,"void Suspend(){Wait(1,c_timeGame);}").shape_families,effect
loop=source.replace("if (selected", "while (selected").replace("current[1]=selected;", "current[1]=selected; Wait(1,c_timeGame);")
assert not scan(loop).shape_families
assert not scan(source.replace("selected=Pick(i);","selected=Pick(i);selected=null;")).shape_families
assert not scan(source.replace("region Pick","region Pick"),'void Leak(){Store(gv_table . pool[1]);}').shape_families
big=scan(source.replace("[4]","[256]"))
assert "ShapeFamily50" not in generate("",[],[],expanded=True,scripts=big)[1]
small=scan(source.replace("RegionRect(Next(),0,10,20)","RegionCircle(Point(1,1),2)"))
circle, roster=generate("",[],[],expanded=True,scripts=small)
verify(circle,roster)
assert "UMSF50_CheckArea(k,0,4+i0,7,true)" in circle
print("PASS closed array components, helper results, reader escape, waits, loop lifetime and damaged packed routes")

runtime=code[code.index("void UMSF47_SaveShape"):code.index("\n}",code.index("region UMSF50_LoadArea"))+2]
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
                 "function "+m[1]+"("+re.sub(r"\b(?:point|string|region|bool|int) ","",m[2])+")",runtime,flags=re.M)
functions=re.sub(r"^(?:string|region)\[(\d+)\] (\w+);",r"let \2=new Array(\1);",functions,flags=re.M)
vm.eval(re.sub(r"^(\s+)(?:region|point|fixed|int|bool|string) ",r"\1let ",functions,flags=re.M))
vm.eval("""
function valid(flag) {
 for(let i=0;i<7;i++) if(!UMSF50_CheckArea("k"+i,0,i,7,flag))return false;
 return true;
}
for(let n=0;n<100;n++){
 let flag=!!(n%2), make=()=>flag?RegionCircle([n,3],2):RegionRect(0,0,n+2,3);
 let same=make(), other=make(), orphan=make();
 let a=[null,same,other,same,same,orphan,orphan];
 a.forEach((v,i)=>UMSF50_SaveArea("k"+i,v,0,i,7,flag));
 a.fill(make());
 umsf50Areas.fill(null); umsf50Keys.fill("");
 if(!valid(flag))throw Error("rejected good bank");
 a=a.map((v,i)=>UMSF50_LoadArea("k"+i,v,0,i,7,flag));
 if(a[0]!==null||a[1]===same||a[1]===a[2]||a[1]!==a[3]||a[4]!==a[1]||
    a[5]!==a[6]||a[5]===a[1]||JSON.stringify(a[1])!==JSON.stringify(same))
    throw Error("changed identity");
 if(umsf50Areas.some(Boolean)||umsf50Keys.some(Boolean)||errors.length)throw Error("leak");
 a[1]=make();
 if(a[1]===a[4]||a[3]!==a[4])throw Error("replay changed dependent alias");
 for(const [k,v] of [["k4Alias",5],["k4Alias",10],["k4Alias",2],["k4L",[17,17]],
                     ["k0Alias",2],["k1Alias",0],["k3H",null]]) {
  let prev=bank.get(k);
  bank.set(k,v);
  if(valid(flag))throw Error("accepted damaged alias "+k);
  bank.set(k,prev);
 }
 if(!valid(flag))throw Error("stale check state");
}
shift=1;
UMSF50_LoadArea("k1",null,0,1,7,true);
if(!errors.length)throw Error("failed geometry readback missed");
""")
print("PASS generated region families x100. Distinct equal bounds, detached alias, null, mutation replay and corruption")
