"""Replay only observed, map-authored placement commands."""
import quickjs
import re
from ums_scenario.analysis.doodad_actions import project
from ums_scenario.frontend.recovery_ast import index, _analysis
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
from ums_scenario.native import core
packed=code+runtime+"void IO(){UMSD47_IO(true);UMSD47_IO(false);}"
def check(script):
    core.verify_doodad_actions(_analysis(),script,note.splitlines())
check(packed)
# A valid count does not prove the right animation, target or height.
for old,new in (('"A"', '"B"'), ('k+"Z",amount','k+"Z",0.0'),
                ('action==1','action==0'), ('site==DoodadFromId(5)','site==DoodadFromId(8)'),
                ('UMSD47_Animation(gv_row[slot].lv_item,1)','UMSD47_Animation(gv_row[slot].lv_item,0)')):
    assert old in packed
    try:
        check(packed.replace(old,new,1))
    except ValueError:
        continue
    raise AssertionError(old)
for corrupt in ("if (!UMSD50_Valid(8,false)) { return; }", "Missing animation target",
                "UMSD47_IO(true);","UMSD47_IO(false);","UMSD47_One(8,save);","UMSD47_Height(gv_row[slot].lv_item,z);"):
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
    direct=tinted+"""
void Move(fixed z) {
    ActorSend(ActorFromDoodad(DoodadFromId(5)), ("SetZ "+FixedToString(z,6)));
    ActorSend(ActorFromDoodad(DoodadFromId(5)),libNtve_gf_SetPosition2DH(3.0,4.0));
    ActorSend(ActorFromDoodad(DoodadFromId(8)),libNtve_gf_SetPosition2DH(z,0.0));
    ActorSend(ActorFromDoodad(DoodadFromId(8)), ("SetZ -22.000000"));
    ActorSend(ActorFromDoodad(DoodadFromId(99)), ("SetZ -22.000000"));
}
"""
    xml=folder/"Objects"
    xml.write_text(xml.read_text().replace('Id="5"', 'Id="5" Position="1,2,-2.015"')
                   .replace('Id="8"', 'Id="8" Position="0,10,0"'))
    from ums_scenario.analysis.doodad_actions import placement_heights
    assert placement_heights(folder,[5,8,9,10])=={5:"-2.015",8:"0"}
    original=xml.read_text()
    for malformed in ("1,2", "1,2,NaN", "1,2,524288", "1,2,1.0;"):
        xml.write_text(original.replace("1,2,-2.015",malformed))
        assert placement_heights(folder,[5,8])=={8:"0"}
    xml.write_text(original.replace("</Objects>",'<ObjectDoodad Id="5" Position="1,2,0"/></Objects>'))
    assert placement_heights(folder,[5,8])=={8:"0"}
    xml.write_text(original)
    out,run,note=project(direct,"",[5,8],Lifecycle(),folder)
    assert 'UMSD47_Height(DoodadFromId(5),z)' in out and 'UMSD47_Height(DoodadFromId(8),-22.0)' in out
    assert 'ActorSend(ActorFromDoodad(DoodadFromId(99))' in out
    assert "DoodadHeight50\t5,8" in note
    combined=out+run+"void IO(){UMSD47_IO(true);UMSD47_IO(false);}"
    assert "UMSD47_Move(DoodadFromId(5),3.0,4.0)" in out
    for old,new in (("UMSD47_Position(5,1,2,save)", "UMSD47_Position(5,2,1,save)"),
                    ("Missing position target", "Other target"),
                    ('"-2.015"', '"0.0"'),('UMSD47_Height(DoodadFromId(5)','UMSD47_Height(DoodadFromId(8)'),
                    ('Missing height placement','Wrong placement'),
                    ('Incomplete doodad tint','Skipped verification'),
                    ('15,121,179 2.000000','15,121,179 3.000000'),
                    ('UMS_LoadReal(k+"H")','UMS_LoadReal(k+"Z")'),
                    ('"C"+k+"C"','"F"+k+"C"'),
                    ('UMS_SaveColor(k+"C"','UMS_SaveColor(k+"Q"')):
        try:
            check(combined.replace(old,new))
        except ValueError:
            continue
        raise AssertionError(old)
assert "UMSD47_Tint(site,shade,hdr);" in out and "UMS_SaveColor" in run
assert not index(out+run)["errors"]
check(out+run+"void IO(){UMSD47_IO(true);UMSD47_IO(false);}")
for bad in (tinted.replace("hdr,0.0","hdr,1.0"),tinted.replace("shade,hdr","Pick(),hdr"),
            tinted+"string libNtve_gf_SetTintColor(color a,fixed b,fixed c){return \"\";}"):
    assert "UMSD47_Tint" not in project(bad,"",[5,8],Lifecycle())[0]
# Evaluate emitted helpers with distinct persistent placements and fresh handles.
vm=quickjs.Context()
body=out.split("// Global Structures")[0]+run
body=re.sub(r"(?m)^(void|string|bool) (\w+)\(",r"function \2(",body)
body=re.sub(r"(?m)^    (int|string|doodad|fixed|bool) ","    let ",body)
body=re.sub(r"\b(int|fixed|bool|doodad|color) (?=\w+[,\)])","",body)
vm.eval("""
let journal={},bank={},a={},h={},sites={5:20,8:30},error="";
let missingActor=null;
const DoodadFromId=id=>sites[id], ActorFromDoodad=x=>x===missingActor?null:x;
const c_animNameDefault=0,c_animFlagPlayForever=1,c_animTimeDefault=2;
function libNtve_gf_PlayAnimation(id,_,name){ a[id]=name; }
function ActorSend(id,msg){h[id]=msg;}
const FixedToString=(v,n)=>v.toFixed(n), IntToString=String;
const DataTableSetInt=(_,k,v)=>journal[k]=v,DataTableSetFixed=DataTableSetInt;
const DataTableGetInt=(_,k)=>journal[k],DataTableGetFixed=DataTableGetInt;
const DataTableValueExists=(_,k)=>k in journal, DataTableValueRemove=(_,k)=>delete journal[k];
const DataTableSetString=(_,k,v)=>error=v;
const UMS_SaveInt=(k,v)=>bank[k]=v,UMS_SaveBool=UMS_SaveInt,UMS_SaveReal=UMS_SaveInt;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const UMSX_BankKeyExists=(_,sec,key)=>key.slice(1) in bank;
const UMS_LoadInt=k=>bank[k]||0,UMS_LoadReal=UMS_LoadInt,UMS_LoadBool=UMS_LoadInt;
const DataTableSetColor=DataTableSetInt,DataTableGetColor=DataTableGetInt;
const UMS_LoadColor=UMS_LoadInt,UMS_SaveColor=UMS_SaveInt;
const libNtve_gf_SetPosition2DH=(x,y)=>x+","+y;
const libNtve_gf_SetTintColor=(color,hdr,duration)=>[color,hdr,duration].join("/");
"""+body)
assert vm.eval("""
UMSD47_IO(true);
for(let pass=0;pass<100;pass++){
 UMSD47_Height(20,-22);UMSD47_Height(30,4);UMSD47_IO(false);
 if(error || h[20]!=="SetZ -2.015" || h[30]!=="SetZ 0")throw Error("bad baseline");
 h[20]="untouched";UMSD47_IO(false);
 if(h[20]!=="untouched")throw Error("duplicate height reset");
}
for(let pass=0;pass<100;pass++){
 UMSD47_Move(20,9,10);UMSD47_Move(30,8,2);UMSD47_IO(false);
 if(error || h[20]!=="1,2" || h[30]!=="0,10")throw Error("bad original position");
 h[20]="untouched";UMSD47_IO(false);
 if(h[20]!=="untouched")throw Error("duplicate position reset");
}
UMSD47_Move(20,0,9);UMSD47_IO(true);
sites={5:31,8:30};
for(let pass=0;pass<100;pass++){
 UMSD47_Move(31,2,4);UMSD47_IO(false);
 if(error || h[31]!=="0,9")throw Error("bad saved position");
}
delete bank[Object.keys(bank).find(k=>k.endsWith("X"))];h[31]="untouched";UMSD47_IO(false);
if(!error.includes("Incomplete saved position") || h[31]!=="untouched")throw Error("truncated position");
bank={};journal={};error="";sites={5:20,8:30};
UMSD47_Animation(20,1);UMSD47_Height(30,0);UMSD47_IO(true);
for(const suffix of ["Z","V"]){
 const key=Object.keys(bank).find(k=>k.endsWith(suffix)), old=bank[key];
 delete bank[key];h[30]="untouched";a[20]="B";UMSD47_IO(false);
 if(a[20]!=="B")throw Error("Earlier placement mutated before detecting last corrupt record");
 if(!error.includes("Incomplete doodad height") || h[30]!=="untouched")throw Error("truncated height");
 error="";bank[key]=old;
}
missingActor=20;error="";a[20]="B";h[30]="untouched";UMSD47_IO(false);
if(!error.includes("Missing animation target") || a[20]!=="B" || h[30]!=="untouched" ||
   Object.hasOwnProperty.call(a,"null"))throw Error("Missing animation actor");
missingActor=null;error="";
sites={5:101,8:null};UMSD47_IO(false);
if(!error.includes("Missing height target"))throw Error("null height target");
error="";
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
for(const suffix of ["T","C","H"]){
 const key=Object.keys(bank).find(k=>k.endsWith(suffix)), old=bank[key];
 delete bank[key];h[101]="untouched";UMSD47_IO(false);
 if(!error.includes("Incomplete doodad tint") || h[101]!=="untouched")throw Error("truncated tint "+suffix);
 error="";bank[key]=old;
}
sites[5]=null;UMSD47_IO(false);
if(!error.includes("Missing tint target"))throw Error("null tint target");
error="";sites[5]=101;missingActor=101;
UMSD47_IO(false);
if(!error.includes("Missing tint target"))throw Error("null actor");
error="";missingActor=null;
const key=Object.keys(journal).find(k=>k.endsWith("H"));
delete journal[key];UMSD47_IO(true);
if(!error.includes("Incomplete live tint"))throw Error("lost live HDR");
error="";journal[key]=0;
bank[Object.keys(bank).find(k=>k.endsWith("A"))]=99;
UMSD47_IO(false);error.includes("Invalid doodad")
""")
print("PASS placed actor height and animation x100, fresh handles, zero, closed commands and invalid ID")
