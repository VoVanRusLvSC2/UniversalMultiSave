"""An ephemeral rectangle survives only through the listener's captured bounds."""
import quickjs
import re
from pathlib import Path
from xml.etree import ElementTree

from region_receipts50 import with_observer
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.compiler.local_listeners import render
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.presentation import binding_key
from ums_scenario.verification.union_listeners import verify

source="""bool gv_first;
trigger gt_exit;
bool Exit(bool a,bool b){return true;}
void InitGlobals(){gv_first=true;}
void InitMap(){InitGlobals();gt_exit=TriggerCreate("Exit");}
void Start(){
    region tmp;
    if ((gv_first==true)){
        tmp=RegionRect(0,1,GetWidth(),9);
        TriggerAddEventUnitRegion(gt_exit,null,tmp,false);
        gv_first=false;
    }
}
"""

def scan(text):
    return scan_scripts(ElementTree.fromstring("<TriggerData><Root/></TriggerData>"), "",{Path("zones.galaxy"):text})

scripts=scan(source)
assert scripts.local_events=={"gv_first":("gt_exit","Exit","tmp","false")}
for guard in ("gv_first", "true==gv_first", "false!=gv_first", "!(!gv_first)"):
    assert scan(source.replace("gv_first==true",guard)).local_events==scripts.local_events
for guard in ("!gv_first", "gv_first==false", "gv_first || Other()", "Other()==true"):
    assert not scan(source.replace("gv_first==true",guard)).local_events
for bad in ("Other(tmp);","gv_first=true;","TriggerExecute(gt_exit,true,false); TriggerDestroy(gt_exit);",
            "TriggerAddEventUnitRegion(gt_exit,null,tmp,true);"):
    assert not scan(source.replace("    region tmp;","    region tmp;"+bad)).local_events
for bad in ("Alias(EventUnitRegion());","gv_first=false;","TriggerDestroy(gt_exit);"):
    assert not scan(source+"void Alter(){"+bad+"}").local_events
code,report=generate("",[],[],expanded=True,scripts=scripts)
assert "LocalListener50\tgv_first\tgt_exit" in report and not index(code)["errors"]
pack=lambda text:text.replace("TriggerAddEventUnitRegion(","UMSX_TriggerAddEventUnitRegion(").replace("TriggerDestroy(","UMSX_TriggerDestroy(")
assert verify([pack(source),pack(code)],report.splitlines())==1
for bad in (pack(source).replace("UMSX_TriggerAdd", "OtherUMSX_TriggerAdd"),
            "// " + pack(source).replace("\n", " "),
            pack(source) * 2):
    try:
        verify([bad,pack(code)],report.splitlines())
    except ValueError:
        continue
    raise AssertionError("incorrect event identity or count accepted")
key=binding_key("gv_first","bool")
assert f'UMS_SaveBool(k,gv_first);' in code
body=render("gv_first",scripts.local_events["gv_first"])
body=body.replace("bool UMSL50_IO"+key+"(int phase)", "function io(phase)")
body=re.sub(r"(?m)^    (string|bool|point|region|trigger) ","    let ",body)
ctx=quickjs.Context()
ctx.eval(with_observer("""
let db={},want=false,events=[],gt_exit={name:"Exit"},gv_first=true,bank={},width=3;
const set=(_,k,v)=>db[k]=v,get=(_,k)=>db[k],DataTableValueExists=(_,k)=>k in db;
const DataTableSetRegion=set,DataTableSetTrigger=set,DataTableSetBool=set;
const DataTableGetRegion=get,DataTableGetTrigger=get,DataTableGetBool=get;
const TriggerCreate=name=>({name}),TriggerEnable=()=>{},TriggerGetFunction=t=>t.name;
const TriggerDestroy=t=>events=events.filter(e=>e[0]!==t),TriggerActiveCount=()=>0;
const TriggerAddEventUnitRegion=(t,u,r,b)=>events.push([t,r,b]);
const RegionRect=(...args)=>args,RegionGetAttachUnit=()=>null,GetWidth=()=>width;
const RegionGetBoundsMin=r=>r.slice(0,2),RegionGetBoundsMax=r=>r.slice(2);
const PointGetX=p=>p[0],PointGetY=p=>p[1];
const UMS_LoadBool=()=>want,libA55E0401_gf_GuiGet=()=>want?"1":"0";
const UMS_SavePoint=(k,p)=>bank[k]=p,UMS_LoadPoint=k=>bank[k]??null;
function start(){"""+source.split("void Start(){")[1].replace("region tmp;","let tmp;")+body+"""
for(let i=0;i<100;i++){
    width=3+i;start();want=false;
    if(!io(0)||!io(3))throw Error("capture");
    const saved=bank;bank={};
    if(io(1))throw Error("missing bounds");
    bank=saved;
    want=true;
    if(!io(2)||!io(3)||events.length||!gv_first)throw Error("rewind");
    if(i%2){width=800;start();}
    want=false;
    if(!io(1)||!io(2)||!io(3)||!io(2))throw Error("restore");
    if(events.length!==1||events[0][0]!==gt_exit||events[0][1][2]!==3+i||events[0][2])throw Error("drift");
    want=true;if(!io(2))throw Error("detach");
}
"""))
print("PASS local region x100, dynamic dimensions, empty checkpoints and repeat restore")
