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
function UMS_LoadBool(key){ return /_[13]UILive$/.test(key) }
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
vm.eval("dialogs.clear();fail=true;calls=[];restore()")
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
