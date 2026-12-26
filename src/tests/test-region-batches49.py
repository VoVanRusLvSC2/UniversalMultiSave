"""Repeated listeners must refer to the same constructed shape in AST order."""
from ums_scenario.frontend.recovery_ast import region_batches

source = """void SetUp() {
    if ((gv_stage.first == true)) {
        gv_stage.pad = RegionRect(-1.0,2.0,3.0,4.0);
        RegionAddRegion(gv_stage.pad, RegionCircle(Point(2.0,3.0),4.0));
        TriggerAddEventUnitRegion(gt_Left,null,gv_stage.pad,true);
        TriggerAddEventUnitRegion(gt_Right,null,gv_stage.pad,false);
        gv_stage.first = false;
    }
}
"""
ops = [
    ["create","gv_stage.pad","rect","-1.0","2.0","3.0","4.0"],
    ["union","gv_stage.pad","circle","2.0","3.0","4.0"],
    ["bind","gv_stage.pad","gt_Left","true"],
    ["bind","gv_stage.pad","gt_Right","false"],
    ["clear","gv_stage.first"],
]
assert region_batches(source)==[["SetUp",2,ops]]
for bad in ("Wait(1,c_timeGame);", "gv_stage.pad=RegionRect(1,2,3,4);",
            "TriggerAddEventUnitRegion(gt_Target,null,gv_other,true);"):
    assert not region_batches(source.replace("RegionAddRegion(",bad+"RegionAddRegion("))
for bad in (source.replace("gv_stage.first = false;",""),source.replace("-1.0","Amount()"),
            source.replace("null,","gv_unit,"),source.replace("null,gv_stage.pad","null,gv_other")):
    assert not region_batches(bad)
print("PASS conditional region batch retains shared identity and listener order")

from pathlib import Path
from xml.etree import ElementTree
from ums_scenario.analysis.globals import scan_scripts
import json
for main,files,name in [(source,{},"MapScript.galaxy"),("",{Path("zones.galaxy"):source},"zones.galaxy")]:
    result=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),main,files)
    batch,=[line for line in result.warnings if line.startswith("RegionBatch49")]
    _,location,owner,recipe=batch.split("\t")
    assert (location,owner,json.loads(recipe))==(name+":2","SetUp",ops)

from ums_scenario.analysis.globals import scan_scripts
from xml.etree import ElementTree
from ums_scenario.fields import generate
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
"""+source
state=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),"",{Path("zones.galaxy"):source})
assert len(state.region_batches)==1
code,report=generate("",[],[],expanded=True,scripts=state)

import quickjs
import re
from ums_scenario.presentation import binding_key
assert "RegionReplay49" in report
for phase in range(4):
    assert f"UMSB49_IO1({phase})" in code
body=code.split("bool UMSB49_IO1(int phase) {",1)[1].split("\n}",1)[0]
body=re.sub(r"(?m)^    (bool|trigger|region) ","    let ",body)
ctx=quickjs.Context()
ctx.eval("""
let gv_stage={first:true,pad:null}, gt_Left={name:"Left"}, gt_Right={name:"Right"};
let events=[],want=false,fail=false,corrupt=false;
function TriggerGetFunction(t){return t.name;}
function TriggerActiveCount(){return 0;}
function TriggerCreate(name){if(fail&&name==="Right")return null; return {name};}
function TriggerDestroy(t){events=events.filter(e=>e[0]!==t);}
function TriggerEnable(){}
function RegionRect(...coords){return {coords,parts:[]};}
function RegionCircle(pos,r){return {pos,r};}
function Point(x,y){return [x,y];}
function RegionAddRegion(a,b){a.parts.push(b);}
function TriggerAddEventUnitRegion(t,u,a,b){events.push([t,a,b]);}
function UMS_LoadBool(k){return want;}
function UMS_LoadInt(k){return corrupt?0:want?1:2147483647;}
function io(phase){"""+body+"""}
for(let i=0;i<100;i++){
    want=false;
    if(!io(0)||!io(1)||!io(2)||!io(2)||!io(3))throw Error("create");
    if(events.length!==2||events[0][1]!==gv_stage.pad||events[1][1]!==gv_stage.pad||
       !events[0][2]||events[1][2]||gv_stage.pad.parts.length!==1)throw Error("alias");
    want=true;fail=true;
    if(io(2)||events.length!==2||gv_stage.first)throw Error("partial swap");
    fail=false;corrupt=true;
    if(io(1)||io(2)||events.length!==2)throw Error("corruption");
    corrupt=false;
    if(!io(2)||!io(3)||events.length||gv_stage.pad!==null)throw Error("revert");
}
""")
print("PASS shared listener batch x100, failed trigger allocation, corrupt keys")
