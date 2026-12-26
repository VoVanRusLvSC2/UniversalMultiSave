"""Replay only observed, map-authored placement commands."""
import quickjs
import re
from ums_scenario.analysis.doodad_actions import project
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.templates import Lifecycle

source = """// Global Structures
// 🚦
void Set(int slot,fixed z){
    ActorSend(ActorFromDoodad(gv_row[slot].lv_item),("SetZ "+FixedToString(z,6)));
    libNtve_gf_PlayAnimation(ActorFromDoodad(gv_row[slot].lv_item),c_animNameDefault,"A",c_animFlagPlayForever,c_animTimeDefault);
}
"""
lifecycle=Lifecycle()
code,runtime,note=project(source,"",[5,8],lifecycle)
assert "EstimatedDoodad" in note and "UMSD47_Animation(gv_row[slot].lv_item,1)" in code
assert "UMSD47_Height(gv_row[slot].lv_item,z)" in code
assert lifecycle.capture==["UMSD47_IO(true);"] and lifecycle.restore==["UMSD47_IO(false);"]
assert not index(code+runtime)["errors"]
for bad in (source.replace("[slot]","[Next()]"), source.replace("ActorFromDoodad","Foreign"),
            source.replace('"A"',"Reward()").replace("z,6","Cost(),6")):
    assert project(bad,"",[5],Lifecycle())==(bad,"","")
assert project(source,"",[],Lifecycle())==(source,"","")
shadow=source+"void ActorSend(actor a,string m){}"
assert project(shadow,"",[1],Lifecycle())==(shadow,"","")
shadow=source.replace("fixed z","fixed z,int c_animTimeDefault")
assert "libNtve_gf_PlayAnimation(ActorFromDoodad(gv_row" in project(shadow,"",[1],Lifecycle())[0]
# A worker may hold every original action, or share actions with map code.
header,worker=source.split("void Set",1)
worker="void Set"+worker
for main in (header,source):
    out,run,report=project(main,worker.replace("Set(","Run("),[5,8],Lifecycle())
    assert "UMSD47_Animation(gv_row[slot].lv_item,1)" in run
    assert "UMSD47_Height(gv_row[slot].lv_item,z)" in run
    assert report.split("\t")[1]==("2" if main==header else "4")
    assert not index(out+run)["errors"]
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_doodad_actions, tokens, pairs
packed=code+runtime+"void IO(){UMSD47_IO(true);UMSD47_IO(false);}"
def check(script):
    stream=list(tokens(script))
    verify_doodad_actions(stream,pairs(stream),[note])
check(packed)
for corrupt in ("UMSD47_IO(true);","UMSD47_IO(false);","UMSD47_One(8,save);","UMSD47_Height(gv_row[slot].lv_item,z);"):
    try:
        check(packed.replace(corrupt,""))
    except ValueError:
        continue
    raise AssertionError(corrupt)
tinted=source+"""
void Paint(doodad site,color shade,fixed hdr) {
    if(site!=null){ActorSend(ActorFromDoodad(site),libNtve_gf_SetTintColor(shade,hdr,0.0));}
}
"""
from pathlib import Path
from tempfile import TemporaryDirectory
from ums_scenario.analysis.doodad_actions import placement_tints
with TemporaryDirectory() as tmp:
    folder=Path(tmp)
    (folder/"Objects").write_text("""<Objects>
      <ObjectDoodad Id="5" TintColor="15,121,179 2.000000"/>
      <ObjectDoodad Id="8" TintColor="256,1,1 0"/>
      <ObjectDoodad Id="9" TintColor="0,0,0 0"/>
      <ObjectDoodad Id="9"/>
      <ObjectDoodad Id="10" TintColor="0,0,0 0&quot;"/>
    </Objects>""")
    assert placement_tints(folder,[5,8,9,10])=={5:"15,121,179 2.000000"}
    out,run,note=project(tinted,"",[5,8],Lifecycle(),folder)
assert "UMSD47_Tint(site,shade,hdr);" in out and "UMS_SaveColor" in run
assert not index(out+run)["errors"]
check(out+run+"void IO(){UMSD47_IO(true);UMSD47_IO(false);}")
for bad in (tinted.replace("hdr,0.0","hdr,1.0"),tinted.replace("shade,hdr","Pick(),hdr"),
            tinted+"string libNtve_gf_SetTintColor(color a,fixed b,fixed c){return \"\";}"):
    assert "UMSD47_Tint" not in project(bad,"",[5,8],Lifecycle())[0]
# Evaluate emitted helpers with distinct persistent placements and fresh handles.
vm=quickjs.Context()
body=out.split("// Global Structures")[0]+run
body=re.sub(r"(?m)^(void|string) (\w+)\(",r"function \2(",body)
body=re.sub(r"(?m)^    (int|string|doodad|fixed) ","    let ",body)
body=re.sub(r"\b(int|fixed|bool|doodad|color) (?=\w+[,\)])","",body)
vm.eval("""
let journal={},bank={},a={},h={},sites={5:20,8:30},error="";
const DoodadFromId=id=>sites[id], ActorFromDoodad=x=>x;
const c_animNameDefault=0,c_animFlagPlayForever=1,c_animTimeDefault=2;
function libNtve_gf_PlayAnimation(id,_,name){ a[id]=name; }
function ActorSend(id,msg){h[id]=msg;}
const FixedToString=(v,n)=>v.toFixed(n), IntToString=String;
const DataTableSetInt=(_,k,v)=>journal[k]=v,DataTableSetFixed=DataTableSetInt;
const DataTableGetInt=(_,k)=>journal[k],DataTableGetFixed=DataTableGetInt;
const DataTableValueExists=(_,k)=>k in journal, DataTableValueRemove=(_,k)=>delete journal[k];
const DataTableSetString=(_,k,v)=>error=v;
const UMS_SaveInt=(k,v)=>bank[k]=v,UMS_SaveBool=UMS_SaveInt,UMS_SaveReal=UMS_SaveInt;
const UMS_LoadInt=k=>bank[k]||0,UMS_LoadReal=UMS_LoadInt,UMS_LoadBool=UMS_LoadInt;
const DataTableSetColor=DataTableSetInt,DataTableGetColor=DataTableGetInt;
const UMS_LoadColor=UMS_LoadInt,UMS_SaveColor=UMS_SaveInt;
const libNtve_gf_SetTintColor=(color,hdr,duration)=>[color,hdr,duration].join("/");
"""+body)
assert vm.eval("""
UMSD47_Animation(20,1);UMSD47_Height(30,0);UMSD47_IO(true);
sites={5:101,8:102};
for(let i=0;i<100;i++){
 UMSD47_Height(102,10);a[101]="B";UMSD47_IO(false);
 if(error || a[101]!=="A" || h[102]!=="SetZ 0.000000")throw Error(error || "bad restore");
}
journal={};a={};h={};UMSD47_IO(false);
a[101]==="A" && h[102]==="SetZ 0.000000" && !h[101] && !a[102]
""")
assert vm.eval("""
for(let i=0;i<100;i++){
 UMSD47_Tint(101,"red",5);UMSD47_IO(false);
 if(h[101]!=="SetTintColor 15,121,179 2.000000" || error)throw Error(error || "bad placement");
 h[101]="untouched";UMSD47_IO(false);
 if(h[101]!=="untouched")throw Error("duplicate reset");
}
UMSD47_Tint(101,"blue",0);UMSD47_IO(true);
for(let i=0;i<100;i++){
 UMSD47_Tint(101,"red",5);UMSD47_IO(false);
 if(h[101]!=="blue/0/0" || error)throw Error(error || "bad tint");
}
bank[Object.keys(bank).find(k=>k.endsWith("A"))]=99;
UMSD47_IO(false);error.includes("Invalid doodad")
""")
print("PASS placed actor height and animation x100, fresh handles, zero, closed commands and invalid ID")
