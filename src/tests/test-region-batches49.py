"""Repeated listeners must refer to the same constructed shape in AST order."""
from ums_scenario.frontend.recovery_ast import region_batches

from pathlib import Path
batch_source=(Path(__file__).parent / "fixtures/region-batch49.galaxy").read_text(encoding="utf-8")
source=batch_source[batch_source.index("void SetUp()"):]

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
source=batch_source

state=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),"",{Path("zones.galaxy"):source})
assert len(state.region_batches)==1

# Call order, definition order and registration order are independent. If the
# world rewinds past registration, the replacement handles must be allocated
# exactly as their original startup helpers were executed.
ordered = source.replace(
    ' gt_Left=TriggerCreate("Left");\n gt_Right=TriggerCreate("Right");',
    " RegisterRight(); RegisterLeft();"
).replace("void InitMap()", """
void RegisterLeft(){gt_Left=TriggerCreate("Left");}
void MakeRight(){gt_Right=TriggerCreate("Right");}
void RegisterRight(){MakeRight();}
void InitMap()""")
assert ordered!=source
ordered_state=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),
                           "", {Path("zones.galaxy"):ordered})
assert list(ordered_state.region_batches[0][2])==["gt_Right","gt_Left"]
ordered_code,ordered_report=generate("",[],[],expanded=True,scripts=ordered_state)
def batch_body(script):
    tail=script.split("bool UMSB49_IO1(int phase) {",1)[1]
    end="\n    return true;\n}"
    return tail[:tail.index(end)]+end[:-2]

replay=batch_body(ordered_code)
assert replay.index('TriggerCreate("Right")') < replay.index('TriggerCreate("Left")')
assert replay.index("TriggerAddEventUnitRegion(gt_Left") < replay.index("TriggerAddEventUnitRegion(gt_Right")
code,report=generate("",[],[],expanded=True,scripts=state)

import quickjs
import re
from ums_scenario.presentation import binding_key
assert "RegionReplay49" in report
for phase in range(4):
    assert f"UMSB49_IO1({phase})" in code
body=batch_body(code)
body=re.sub(r"(?m)^    (bool|trigger|region|point|string) ","    let ",body)
ctx=quickjs.Context()
ctx.eval("""
let gv_stage={first:true,pad:null}, gt_Left={name:"Left"}, gt_Right={name:"Right"};
let events=[],want=false,fail=false,corrupt=false;
function TriggerGetFunction(t){return t.name;}
function TriggerActiveCount(){return 0;}
function TriggerCreate(name){if(fail&&name==="Right")return null; return {name,enabled:true};}
function TriggerDestroy(t){events=events.filter(e=>e[0]!==t);}
function TriggerEnable(t,on){t.enabled=on;}
function TriggerIsEnabled(t){return t.enabled;}
let bounds="-2.000000 -1.000000 6.000000 7.000000";
function RegionGetAttachUnit(a){return a.host??null;}
function RegionGetBoundsMin(a){return [Math.min(a.coords[0],a.parts[0].pos[0]-a.parts[0].r),-1];}
function RegionGetBoundsMax(a){return [6,7];}
function PointGetX(p){return p[0];}
function PointGetY(p){return p[1];}
function FixedToString(x,n){return x.toFixed(n);}
function StringWord(s,i){return s.split(" ")[i-1]??"";}
function UMS_SaveString(k,v){bounds=v;}
function UMS_LoadString(k){return bounds;}
function RegionRect(...coords){return {coords,parts:[]};}
function RegionCircle(pos,r){return {pos,r};}
function Point(x,y){return [x,y];}
function RegionAddRegion(a,b){a.parts.push(b);}
function TriggerAddEventUnitRegion(t,u,a,b){events.push([t,a,b]);}
function UMS_LoadBool(k){return want;}
function libA55E0401_gf_GuiGet(k){return want?"1":"0";}
function UMS_LoadInt(k){return corrupt?0:want?1:2147483647;}
function io(phase){"""+body+"""}
for(let i=0;i<100;i++){
    want=false;
    const intact=bounds;
    for(const broken of ["0 1 2 3", "x y z w", "-2.000000 -1.000000 6.000000 8.000000"]){
        bounds=broken;
        if(io(1)||io(2)||events.length||gv_stage.pad!==null||!gv_stage.first)
            throw Error("wrong bounds published");
    }
    bounds=intact;
    if(!io(0)||!io(1)||!io(2)||!io(2)||!io(3))throw Error("create");
    if(events.length!==2||events[0][1]!==gv_stage.pad||events[1][1]!==gv_stage.pad||
       !events[0][2]||events[1][2]||gv_stage.pad.parts.length!==1)throw Error("alias");
    if(!io(0))throw Error("capture");
    gv_stage.pad.coords[0]=-9;
    if(io(2)||io(3))throw Error("bounds drift");
    gv_stage.pad.coords[0]=-1;
    const saved=bounds; bounds="";
    if(io(1)||io(2))throw Error("missing bounds");
    bounds=saved;
    if(!io(3))throw Error("readback");
    want=true;fail=true;
    if(io(2)||events.length!==2||gv_stage.first)throw Error("partial swap");
    fail=false;corrupt=true;
    if(io(1)||io(2)||events.length!==2)throw Error("corruption");
    corrupt=false;
    if(!io(2)||!io(3)||events.length||gv_stage.pad!==null)throw Error("revert");
}
""")
print("PASS shared listener batch x100, failed trigger allocation, corrupt keys")

def inventory(text):
    root=ElementTree.fromstring("<TriggerData><Root/></TriggerData>")
    return scan_scripts(root,"",{Path("zones.galaxy"):text}).region_batches

for extra in ("TriggerWaitForTrigger(gt_Left,true);", "Unknown(gv_stage.pad);",
              "gv_stage.first=true;", "TriggerDestroy(gt_Right);", "Read(gv_stage);",
              "TriggerAddEventUnitRegion(gt_Left,null,gv_stage.pad,true);"):
    assert not inventory(source+"void UnknownCaller(){"+extra+"}"), extra
assert not inventory(source.replace('TriggerCreate("Right")','TriggerCreate("Left")'))
assert inventory(source+"void Observe(){RegionContainsPoint(gv_stage.pad,Point(1,1));}")

from ums_scenario.verification.region_batches import verify_batches
from ums_scenario.parser.lexer import tokens,pairs
def audit(script,packed=False):
    stream=list(tokens(script))
    verify_batches(stream,pairs(stream),report.splitlines(),packed=packed)

audit(code)
for candidate,valid in [(ordered_code,True),(code,False)]:
    stream=list(tokens(candidate))
    try:
        verify_batches(stream,pairs(stream),ordered_report.splitlines())
    except ValueError:
        assert not valid
    else:
        assert valid, "Accepted reordered handler creation"
instrumented=code.replace("TriggerAddEventUnitRegion(","UMSX_TriggerAddEventUnitRegion(")
audit(instrumented.replace("TriggerDestroy(","UMSX_TriggerDestroy("),True)
try:
    audit(instrumented,True)
except ValueError:
    pass
else:
    raise AssertionError("Missing packed destruction hook")
assert "Supported\tregion\tgv_stage.pad\tOrdered shared registration" in report
for old,new in (("RegionGetBoundsMin(umsbArea0)","RegionGetBoundsMax(umsbArea0)"),
                ("umsbArea0=gv_stage.pad;","umsbArea0=null;"),
                ("gt_Left,null,gv_stage.pad,true","gt_Left,null,gv_stage.pad,false"),
                ("UMSB49_IO1(2)","UMSB49_IO1(0)"),
                ("RegionAddRegion(umsbArea0,umsbPart)","RegionAddRegion(umsbArea0,umsbArea0)")):
    assert old in code
    try:
        audit(code.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)

# Literal cells use the loop field's bank prefix, never a hash of the
# concrete element expression. Unused cells must stay null on both sides.
sample="""bool gv_first;
region[4] gv_zones;
trigger gt_Left;
bool Left(bool a,bool b){return true;}
void InitGlobals(){gv_first=true;}
void InitMap(){InitGlobals();gt_Left=TriggerCreate("Left");}
void SetUp(){
 if(gv_first==true){
 gv_zones[1]=RegionRect(1,2,3,4);
 gv_zones[3]=RegionRect(2,3,4,5);
 TriggerAddEventUnitRegion(gt_Left,null,gv_zones[1],true);
 TriggerAddEventUnitRegion(gt_Left,null,gv_zones[3],false);
 gv_first=false;
 }
}
"""

for bad in (sample.replace("region[4]", "region[3]"),
            sample.replace("gv_zones[1]", "gv_zones[gv_first]"),
            sample+"void Alias(){ Unknown(gv_zones[1]); }",
            sample+"void Change(){ gv_zones[2]=RegionRect(1,2,3,4); }",
            sample+"void Reset(){ gv_first=true; }"):
    assert not inventory(bad)
state=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),"",{Path("zones.galaxy"):sample})
code,report=generate("",[],[],expanded=True,scripts=state)
assert "Supported\tregion\tgv_zones[i0]\tOrdered shared registration" in report
audit(code)
prefix=binding_key("gv_zones[i0]","region")
for i in range(4):
    assert f'UMS_LoadInt("{prefix}_{i}")' in code
body=batch_body(code)
body=re.sub(r"(?m)^    (bool|trigger|region|point|string) ","    let ",body)
ctx.eval("""
let gv_first=true,gv_zones=[null,null,null,null],badSlot=false;
function UMS_LoadInt(key){
 const slot=Number(key.split("_").pop());
 if(slot===2 && badSlot)return 7;
 if(want || slot===0 || slot===2)return 1;
 return slot===1?2147483647:2147483646;
}
function RegionGetBoundsMin(a){return [1,2];}
function ioArray(phase){"""+body+"""}
bounds="1.000000 2.000000 6.000000 7.000000";
for(let n=0;n<100;n++){
 want=false;badSlot=true;
 if(ioArray(1)||ioArray(2)||events.length)throw Error("occupied hole");
 badSlot=false;
 if(!ioArray(1)||!ioArray(2)||!ioArray(2)||!ioArray(3))throw Error("recreate cells");
 if(events.length!==2||events[0][1]!==gv_zones[1]||events[1][1]!==gv_zones[3])throw Error("cell identity");
 gv_zones[2]={};
 if(ioArray(0)||ioArray(3))throw Error("unexpected cell");
 gv_zones[2]=null;
 want=true;
 if(!ioArray(2)||!ioArray(3)||events.length||gv_zones.some(Boolean))throw Error("remove array");
}
""")
print("PASS sparse region array x100, literal keys, subscription order and corrupt empty cells")

for old,new in (("return gv_zones[1];","return gv_zones[3];"),
                (f'UMS_LoadInt("{prefix}_3")==key', f'UMS_LoadInt("{prefix}_1")==key')):
    assert old in code
    try:
        audit(code.replace(old,new))
    except ValueError:
        continue
    raise AssertionError("Misdirected region lookup "+old)

# Mixed array sizes and reversed startup guard. The independent rectangle
# must retain its own serializer and never be registered as a listener.
record=sample.replace("bool gv_first;\nregion[4] gv_zones;", """
struct Group { bool ready; region box; region[3] left; region[4] right; };
Group gv_group;""").replace("gv_first=true;", "").replace("gv_first=false;", "")
record=record.replace("gv_first==true){", """gv_group.ready==false){
 gv_group.ready=true;
 gv_group.box=RegionRect(1,2,3,4);""")
record=record.replace("gv_zones[1]","gv_group.left[1]").replace("gv_zones[3]","gv_group.right[3]")
record+="void Observe(){RegionGetCenter(gv_group.left[1]);}"
state=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),"",{Path("zones.galaxy"):record})
assert len(state.region_batches)==1 and "gv_group.box" in state.private_shapes
for bad in ("Escape(gv_group.left[1]);","Escape(gv_group.box);","gv_group.ready=false;",
            "RegionGetCenter(gv_group.right[1]);","Escape(gv_group);"):
    assert not inventory(record+"void Later(){"+bad+"}"),bad
code,report=generate("",[],[],expanded=True,scripts=state)
audit(code)
for member in ("left","right"):
    assert f"Supported\tregion\tgv_group.{member}[i0]\tOrdered shared registration" in report
body=batch_body(code)
body=re.sub(r"(?m)^    (bool|trigger|region|point|string) ","    let ",body)
ctx.eval(("""
let gv_group={ready:false,left:[null,null,null],right:[null,null,null,null]};
function UMS_LoadInt(key){
 const slot=Number(key.split("_").pop());
 if(!want)return 1;
 if(key==="@left_1")return 2147483647;
 if(key==="@right_3")return 2147483646;
 return 1;
}
function ioGroup(phase){"""+body+"""}
for(let n=0;n<100;n++){
 want=true;
 if(!ioGroup(1)||!ioGroup(2)||!ioGroup(3)||!gv_group.ready)throw Error("group replay");
 if(events.length!==2||events[0][1]!==gv_group.left[1]||events[1][1]!==gv_group.right[3])throw Error("group identity");
 want=false;
 if(!ioGroup(2)||!ioGroup(3)||events.length||gv_group.ready)throw Error("reverse guard");
}
""").replace("@left",binding_key("gv_group.left[i0]","region")).replace("@right",binding_key("gv_group.right[i0]","region")))
print("PASS record arrays with independent shape and inverted guard x100")

import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_startup_regions
def verify_cells(script, rows):
    stream=list(tokens(script))
    return verify_startup_regions(stream,pairs(stream),rows)
assert verify_cells(code,report.splitlines())==2
for invalid,rows in [
    (code.replace("return gv_group.right[3];","return gv_group.left[1];"),report.splitlines()),
    (code,[r for r in report.splitlines() if not r.startswith("RegionReplay49")]),
    (code,[r for r in report.splitlines() if not r.startswith("RegionBatch49")]),
    (code,report.splitlines()*2),
]:
    try:
        verify_cells(invalid,rows)
    except ValueError:
        continue
    raise AssertionError("Invalid array dispatch accepted")

short=code.replace("while (i0<4)", "while (i0<3)")
assert short!=code
try:
    audit(short)
except ValueError as exc:
    assert "region transfer" in str(exc)
else:
    raise AssertionError("Truncated array loop")

# The shadow check must match the full index even for malformed fragments.
from ums_scenario.frontend.recovery_ast import _query, _parser_input, index
import json

for sample in (source, source+"void RegionRect() {}", "void Prototype();",
               "/* void Hidden(){} */ void Real(){string x=\"RegionCircle\";}",
               "void broken( {"):
    found=_query("umsDefinedFunctions",_parser_input(sample))
    tree=index(sample)
    if tree["errors"]:
        assert found is None
    else:
        assert set(json.loads(found))=={row[2] for row in tree["functions"]}
print("PASS shared registration shadow check agrees with the full Recovery index")

# A subscribed field can already have an independent shape before the first
# registration. Both states save a live key and have different geometry.
startup=batch_source.replace("gv_stage.first=true;",
    "gv_stage.first=true;gv_stage.pad=RegionRect(8,9,10,11);")
state=scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"),
                   "",{Path("zones.galaxy"):startup})
assert len(state.region_batches)==1
code,report=generate("",[],[],expanded=True,scripts=state)
assert "Supported\tregion\tgv_stage.pad\tOrdered shared registration" in report
audit(code)
assert "RegionRect(8,9,10,11)" in code
try:
    audit(code.replace("RegionRect(8,9,10,11)","RegionRect(8,9,10,12)"))
except ValueError:
    pass
else:
    raise AssertionError("Wrong startup geometry accepted")
body=re.sub(r"(?m)^    (bool|trigger|region|point|string) ","    let ",batch_body(code))
ctx.eval("""
function UMS_LoadInt(k){return corrupt?1:2147483647;}
function RegionGetBoundsMin(a){return a.parts.length?[-2,-1]:a.coords.slice(0,2);}
function RegionGetBoundsMax(a){return a.parts.length?[6,7]:a.coords.slice(2);}
function replayStartup(phase){"""+body+"""}
gv_stage={first:true,pad:RegionRect(8,9,10,11)};
want=true;
if(!replayStartup(0))throw Error("capture startup");
const before=bounds,after="-2.000000 -1.000000 6.000000 7.000000";
if(before!=="8.000000 9.000000 10.000000 11.000000")throw Error("missing original bounds");
for(let n=0;n<100;n++){
    want=false;
    if(replayStartup(1)||replayStartup(2)||events.length)throw Error("swapped bank bounds");
    bounds=after;
    if(!replayStartup(1)||!replayStartup(2)||!replayStartup(3)||!replayStartup(0))throw Error("setup");
    const ref=gv_stage.pad;
    if(bounds!==after||events.length!==2||events.some(e=>e[1]!==ref))throw Error("listener identity");
    want=true;
    if(replayStartup(1)||replayStartup(2))throw Error("stale registration bounds");
    bounds=before;
    corrupt=true;
    if(replayStartup(1)||replayStartup(2))throw Error("null key");
    corrupt=false;
    fail=true;
    if(replayStartup(2)||gv_stage.pad!==ref||events.length!==2)throw Error("early swap");
    fail=false;
    if(!replayStartup(1)||!replayStartup(2)||!replayStartup(3))throw Error("rewind");
    const initial=gv_stage.pad;
    if(!initial||initial===ref||events.length||!gv_stage.first||initial.parts.length)throw Error("startup identity");
    if(!replayStartup(2)||gv_stage.pad!==initial)throw Error("repeated startup");
    initial.coords[0]=7;
    if(replayStartup(3))throw Error("startup drift");
    initial.coords[0]=8;
    if(!replayStartup(0)||bounds!==before)throw Error("recapture");
}
""")
print("PASS startup shape and active listeners x100, damaged keys and bounds, atomic rewind")
