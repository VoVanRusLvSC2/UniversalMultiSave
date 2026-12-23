"""Only reconstruct proven UI factories from an editable include."""
import xml.etree.ElementTree as ET
from ums_scenario.analysis.globals import scan_scripts
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.fields import generate

root=ET.fromstring("<TriggerData/>")
source="""
struct Hud {
    int[4] lv_box;
    int[4] lv_picture;
};
Hud gv_hud;
void Attach(int p) {
    DialogCreate(65,30,c_anchorCenter,0,0,true);
    gv_hud.lv_box[p]=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[p],30,15,c_anchorTopLeft,0,0,StringToText(""),"a.dds",c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    gv_hud.lv_picture[p]=DialogControlLastCreated();
    GrantReward();
}
void Drop(int p) {
    DialogDestroy(gv_hud.lv_box[p]);
}
"""
def prepare(text, main=""):
    return scan_scripts(root,main,{"hud":text})

state=prepare(source)
assert len(state.widget_recipes)==2, state.widget_recipes
code,report=generate("",[],[],expanded=True,scripts=state)
assert "GrantReward" not in code
assert "UMSL47_ChildLive(gv_hud.lv_picture[i0],gv_hud.lv_box[i0])" in code, str(report)[:700]
assert code.index("DialogCreate(65,30") < code.index("libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[i0]")
assert not index(code)["errors"],index(code)["errors"][:2]
assert not prepare(source.replace("65","Compute()")).widget_recipes
assert not prepare(source.replace("GrantReward();","Leak(gv_hud.lv_box[p]);")).widget_recipes
assert not prepare(source, "void Setup(){DialogCreate(1,1,1,1,1,false);Leak(gv_hud);}").widget_recipes
for bad in (source.replace("[p],30","[p+1],30"),source.replace('"a.dds"',"GetImage()"),
            source.replace("GrantReward();","gv_hud.lv_picture[p]=Other();")):
    assert list(prepare(bad).widget_recipes)==["gv_hud.lv_box[]"]
print("PASS AST include recreation orders dialog before child and rejects opaque, aliased or mismatched bindings")
assert not prepare("int c_anchorCenter;"+source).widget_recipes
assert not prepare(source.replace("c_anchorCenter","c_anchorUnknown")).widget_recipes

# Exercise emitted loops with two independent visible slots and two absent ones.
import quickjs
import re
vm=quickjs.Context()
start=code.rindex("void ",0,code.index("DialogCreate(65"))
from ums_scenario.parser.lexer import pairs, tokens
tail=code[code.index("{",start):]
stream=list(tokens(tail))
body=tail[:stream[pairs(stream)[0]].end]
vm.eval("""
let gv_hud={lv_box:[0,0,0,0],lv_picture:[0,0,0,0]}, errors=[],calls=[],fail=false;
let dialogs=new Set(),controls=new Map(),seq=0;
const Color=()=>1,StringToText=String,IntToString=String;
const c_anchorCenter=4,c_anchorTopLeft=0,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0;
let enabled=true,dead=[],claims=new Map(),bad=false;
function UMS_LoadBool(key){ return enabled && /_[13]UILive$/.test(key) }
function UMS_LoadInt(key){return bad?0:(UMS_LoadBool(key.replace("Slot47","UILive"))?2:1)}
function UMSL47_Claim(key,child,id){claims.set(key,id);return id}
function UMSL47_Owns(key,child,id){return claims.get(key)===id}
function UMSL47_DialogDestroy(id){dialogs.delete(id);dead.push(id)}
function UMSL47_DialogControlDestroy(id){controls.delete(id);dead.push(id)}
function UMSL47_ForgetControl(){}
function UMSL47_DialogLive(id){return dialogs.has(id)}
function UMSL47_ImageLive(id){return dialogs.has(controls.get(id))}
function UMSL47_ChildLive(id,d){return UMSL47_ImageLive(id)&&controls.get(id)===d}
function DialogCreate(){if(fail)return 0;dialogs.add(++seq);return seq}
function UMSL47_DialogLastCreated(){return seq}
function libNtve_gf_CreateDialogItemImage(parent){controls.set(++seq,parent);return seq}
function UMSL47_DialogControlLastCreated(){return seq}
function DataTableSetString(_,key,data){errors.push(key)}
function UMSL47_Widget(k,id,control){calls.push(id)}
function restore()"""+re.sub(r"\b(int|string|bool|fixed) ","let ",body))
for i in range(100):
    vm.eval("dialogs.clear();calls=[];restore();restore();")
    assert vm.eval("dialogs.size===2 && calls.length===8 && errors.length===0")
    assert vm.eval("gv_hud.lv_box[0]===0 && gv_hud.lv_picture[2]===0")
    assert vm.eval("[1,3].every(p=>UMSL47_ChildLive(gv_hud.lv_picture[p],gv_hud.lv_box[p]))")
vm.eval("enabled=false;restore();restore();")
assert vm.eval("dead.length===2 && dialogs.size===0 && gv_hud.lv_box.every(id=>!id) && gv_hud.lv_picture.every(id=>!id)")
vm.eval("gv_hud.lv_box[1]=DialogCreate();restore()")
assert vm.eval("dialogs.size===1 && dead.length===2 && !gv_hud.lv_box[1]")
vm.eval("enabled=true;restore();bad=true;restore()")
assert vm.eval("errors.length===8 && dialogs.size===3 && dead.length===2")
vm.eval("errors=[];bad=false;dialogs.clear();fail=true;calls=[];restore()")
assert vm.eval("calls.length===0 && errors.length===4 && errors.every(k=>k==='UMS.VerifyError')")
print("PASS 100 simulated include UI losses, repeated restore, disabled slots and constructor failure")

from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import widget_factories,verify
factories=widget_factories(report.splitlines() if isinstance(report,str) else report)
assert len(factories)==2, factories
verify(code,factories=factories)
for old in ("gv_hud.lv_box[i0]=DialogCreate(65","DialogCreate(65","UMSL47_ChildLive(","libNtve_gf_CreateDialogItemImage("):
    try:
        verify(code.replace(old,"Missing("),factories=factories)
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS packed widget factory inventory requires creation and verification for each reported key")
verify(code.replace("libNtve_gf_CreateDialogItemImage(", "UMSX_libNtve_gf_CreateDialogItemImage("),factories=factories)
try:
    verify(code.replace("gv_hud.lv_box[i0]=DialogCreate(", "gv_other[i0]=DialogCreate("),factories=factories)
except ValueError:
    pass
else:
    raise AssertionError("Mismatched creation target accepted")

# Integrate the actual rewritten assignments, data-table generations and
# generated save/prepare loops. Only the engine and property payload are mocked.
files={"hud":source}
scan_scripts(root,"",files)
hud=files["hud"]
assert not index(hud)["errors"]
def install(text):
    text=re.sub(r"^(?:bool|void|int) (\w+)\(([^)]*)\)",lambda m:
                "function "+m[1]+"("+re.sub(r"\b(?:int|bool|string) ","",m[2])+")",text,flags=re.M)
    vm.eval(re.sub(r"^(\s+)(?:string|int|bool) ",r"\1let ",text,flags=re.M))

vm=quickjs.Context()
vm.eval("""
let gv_hud={lv_box:[0,0,0,0],lv_picture:[0,0,0,0]}, errors=[],grants=0;
let engine=new Set(),pictures=new Map(),seq=0,lastBox,lastPicture;
let table=new Map(),bank=new Map(),releases=0;
const Color=()=>1,StringToText=String,IntToString=String;
const c_anchorCenter=4,c_anchorTopLeft=0,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0;
function DataTableValueExists(_,k){return table.has(k)}
function DataTableGetInt(_,k){return table.get(k)||0}
function DataTableGetBool(_,k){return !!table.get(k)}
function DataTableSetInt(_,k,v){table.set(k,v)}
function DataTableSetBool(_,k,v){table.set(k,v)}
function DataTableSetString(_,k,v){errors.push([k,v])}
function DialogCreate(){lastBox=++seq;engine.add(lastBox);return lastBox}
function DialogLastCreated(){return lastBox}
function DialogControlLastCreated(){return lastPicture}
function DialogControlGetDialog(id){if(!pictures.has(id))throw Error("stale getter");return pictures.get(id)}
function libNtve_gf_CreateDialogItemImage(parent){
 if(!engine.has(parent))throw Error("missing parent");
 lastPicture=++seq;pictures.set(lastPicture,parent);return lastPicture
}
function DialogDestroy(id){
 if(!engine.delete(id))throw Error("double dialog release");
 for(let [c,d] of pictures)if(d===id)pictures.delete(c)
}
function DialogControlDestroy(id){if(!pictures.delete(id))throw Error("double control release");releases++}
function GrantReward(){grants++}
function UMSL47_ForgetControl(){}
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_SaveBool(k,v){bank.set(k,v)}
function UMS_SaveString(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_LoadBool(k){return !!bank.get(k)}
function UMSL_Widget(k,id,parent,control,save){
 if(!engine.has(parent)||(control&&pictures.get(id)!==parent))throw Error("stale payload");
 if(save)UMS_SaveBool(k+"UILive",true)
}
""")
install(hud[:hud.index("struct Hud")]+hud[hud.index("void Attach"):])
install(Path("ums_scenario/galaxy/ObservedWidget.galaxy").read_text(encoding="utf-8-sig"))
install(code[code.index("void UMS_AutoSave"):code.index("void UMS_AutoRestore")])
install("void restore() "+body)
for i in range(100):
    vm.eval("""
    UMS_AutoSave(); Attach(0); Attach(2); restore(); restore();
    if(engine.size||pictures.size)throw Error("future UI survived");
    Attach(1); UMS_AutoSave();
    seq=gv_hud.lv_box[1]-1; Drop(1); Attach(3);
    restore();restore();
    if(engine.size!==1 || pictures.size!==1 || !engine.has(gv_hud.lv_box[1]) || gv_hud.lv_box[3])
        throw Error("recycled generation collided");
    UMSL47_DialogControlDestroy(gv_hud.lv_picture[1]);
    UMS_AutoSave();
    lastPicture=libNtve_gf_CreateDialogItemImage(gv_hud.lv_box[1]);
    gv_hud.lv_picture[1]=UMSL47_Claim(childKey,true,UMSL47_DialogControlLastCreated());
    restore();restore();
    if(pictures.size||!engine.has(gv_hud.lv_box[1]))throw Error("future child survived");
    Drop(1);
    """.replace("childKey",next(key[:-1]+'_1"' for key,value in factories.items() if value[0]=="Control")))
# One explicit and one rollback-induced control release per cycle.
assert vm.eval("errors.length===0 && grants===400 && releases===200")
print("PASS 100 generated capture/rebuild/retire cycles with recycled dialog and child IDs and no extra reward")

from check_compiled import verify_claims
verify_claims([hud],factories)
for broken in (hud.replace("IntToString(p)","IntToString(q)"),hud+hud,
               hud.replace("UMSL47_Claim(","// UMSL47_Claim(")):
    try:
        verify_claims([broken],factories)
    except ValueError:
        continue
    raise AssertionError("Unverified slot claim")
print("PASS packed ownership requires exactly one field-matched claim with the same array index")
