"""Switch one field between an authored region, a fresh rectangle and null."""
from pathlib import Path
import tempfile
import re
import xml.etree.ElementTree as ET
import quickjs
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.presentation import binding_key
from ums_scenario.templates import galaxy

source="""
region gv_grid;
void InitMap(){gv_grid=RegionFromId(1);}
void Make(fixed width){gv_grid=RegionRect(2.0,3.0,width,5.0);}
void End(){gv_grid=null;}
"""
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    (root/"Regions").write_text('<Regions><region id="1"/><region id="2"/></Regions>')
    def scan(s):
        return scan_scripts(ET.fromstring("<TriggerData/>"),s,{},root)
    state=scan(source)
    assert state.mixed_regions=={"gv_grid":((1,),())},state.mixed_regions
    code,report=generate(source,[],[],expanded=True,scripts=state)
    verify_worker(code)
    assert "Supported\tregion\tgv_grid\tPlaced ID or constructed rectangle" in report
    for extra in ("Store(gv_grid);","RegionAddRegion(gv_grid,RegionFromId(1));",
                  "gv_grid=RegionFromId(3);","gv_grid=RegionCircle(Point(0,0),1.0);"):
        assert not scan(source+"void Change(){"+extra+"}").mixed_regions,extra
    visible=source+"void Show(){VisRevealerCreate(1,gv_grid);}"
    _,review=generate(visible,[],[],expanded=True,scripts=scan(visible))
    assert "Partial\tregion\tgv_grid\tPlaced ID or constructed rectangle" in review
key=binding_key("gv_grid","region")
for step in ("Save","Load","Valid"):
    assert code.count("UMSF49_Mixed"+step+key+"(")>=2
body=code[code.index("bool UMSF49_MixedAllowed"+key):]
body=body[:body.index("\n}",body.index("region UMSF49_MixedLoad"))+2]
body=galaxy("WaitShapes").replace("UMSW_","UMSF47_")+galaxy("PrivateRegion")+body
body=re.sub(r"^(?:bool|void|region) (\w+)\(([^)]*)\)",lambda m:
            "function "+m[1]+"("+re.sub(r"\b(?:bool|string|region|point|int) ","",m[2])+")",body,flags=re.M)
body=re.sub(r"^(\s+)(?:region|point|int|fixed) ",r"\1let ",body,flags=re.M)
vm=quickjs.Context()
vm.eval("""
let bank={},placed={},error='';
function UMSF47_RegionKey(a){return a===null?1:a===placed?3:0}
function UMS47_regionSave(k,a){bank[k]=UMSF47_RegionKey(a)}
function UMS47_regionLoad(k){return bank[k]===1?null:placed}
function UMS47_regionValid(k){return bank[k]===1||bank[k]===3||bank[k]===4}
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
const UMS_SavePoint=UMS_SaveInt, UMS_LoadPoint=k=>bank[k]||null;
const PointGetX=p=>p[0],PointGetY=p=>p[1],RegionGetBoundsMin=a=>a[0],RegionGetBoundsMax=a=>a[1];
function RegionRect(a,b,c,d){return [[a,b],[c,d]]}
function DataTableSetString(_,k,v){error=v}
"""+body)
vm.eval("""
for(let i=0;i<100;i++){
    let area=RegionRect(-5,0,i,10);
    for(let x of [area,placed,null]){
        bank={};
        UMSF49_MixedSave@key('a',x);
        let y=UMSF49_MixedLoad@key('a',x===area?placed:area);
        if(error|| (x===area?(y===x||JSON.stringify(y)!==JSON.stringify(x)):x!==y))throw Error('restore');
        delete bank.aMode;
        if(UMSF49_MixedValid@key('a'))throw Error('missing mode');
    }
}
for(let bad of [{aMode:1,a:4},{aMode:2,a:3},{aMode:2,a:1}]){
    bank=bad;if(UMSF49_MixedValid@key('a'))throw Error('invalid shape');
}
""".replace("@key",key))
print("PASS placed and rectangle code collision, null, damaged geometry and alias exclusions x100")

from ums_scenario.analysis.vision_registry import observe_vision
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.templates import Lifecycle
state=ScriptState(rows=[("gv_eye","revealer",[])])
state.mixed_regions={"gv_grid":((1,),("VisRevealerCreate/2/1",))}
files={"actor":'include "TriggerLibs/NativeLib"\n'+source+
       'revealer gv_eye;void See(){gv_eye=VisRevealerCreate(1,gv_grid);}'}
worker,owners=observe_vision(files,"","",state,(1,2),Lifecycle())
assert "gv_eye" in owners
hooks=files["actor"]
assert hooks.index("int UMSR49_MixedRecipe(region area);")<hooks.index("region gv_grid;")
assert "area==gv_grid" not in hooks and "area==gv_grid" in worker
verify_worker(hooks+"\n"+worker)
vm=quickjs.Context()
vm.eval("""
let gv_grid={},placed={},umsr47Cursor=0,umsr47Recent=[],umsr47Kind=[];
let active={},umsr47Top=1,umsr47Area=[null,active],umsr47Live=[null,{}],umsr47Recipe=[0,3];
function RegionFromId(i){return i===1?placed:null}
""")
for name,src in (("UMSR47_Tag",hooks),("UMSR47_Recipe",hooks),("UMSR49_MixedRecipe",worker)):
    body=src[src.index(name+"("):]
    body=body[:body.index("\n}")+2]
    vm.eval("function "+re.sub(r"\b(?:int|region) ","",body).replace("i=0;","let i=0;").replace("    j;","    let j;"))
vm.eval("""
UMSR47_Tag(gv_grid,2);
for(let n=0;n<300;n++)UMSR47_Tag({},3);
if(UMSR47_Recipe(gv_grid)!==2||UMSR47_Recipe({})!==0)throw Error('expired region');
if(UMSR47_Recipe(active)!==3)throw Error('missing live region');
umsr47Live[1]=null;
if(UMSR47_Recipe(active)!==0)throw Error('retired region');
gv_grid=placed;
if(UMSR47_Recipe(gv_grid)!==4)throw Error('placed region shadowed');
""")
print("PASS vision fallback after 300 temporary regions, placed precedence and include order")

from ums_scenario.verification.mixed_regions import verify
from ums_scenario.parser.lexer import tokens,pairs
def audit(s,ids=(1,2),rows=report):
    stream=list(tokens(s))
    verify(stream,pairs(stream),rows.splitlines(),ids)
audit(code)
for edited,ids,rows in (
    (code,(2,),report),
    (code,(1,2),""),
    (code.replace("mode==2","mode==3"),(1,2),report),
    (code.replace("MixedSave"+key+"(k,gv_grid)", "MixedSave"+key+"(k,null)"),(1,2),report),
    (code.replace("MixedValid"+key+"(k)", "true"),(1,2),report),
):
    try:
        audit(edited,ids,rows)
    except ValueError:
        continue
    raise AssertionError("accepted corrupted mixed region transfer")
print("PASS packed manifest, mode, owner and preflight mutation checks")
