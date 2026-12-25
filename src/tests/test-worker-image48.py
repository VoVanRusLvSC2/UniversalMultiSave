"""Exercise the emitted worker image transitions, including recycled IDs."""
import quickjs
import re
from pathlib import Path
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import verify_worker
from ums_scenario.analysis.ui_factory import worker_transfer

vm=quickjs.Context()
from tracked_source import tracked_source
source=tracked_source()
key_body=re.search(r"^void UMSX_Key\(.*?^}",source,re.S|re.M)[0]
for code in (key_body,galaxy("ForgetControl")):
    verify_worker(code)
    code=re.sub(r"^void (\w+)\(",r"function \1(",code,flags=re.M)
    code=re.sub(r"^    (?:int|string) ","    let ",code,flags=re.M)
    vm.eval(re.sub(r"\b(?:int|string) (?=\w+[,)])","",code))
recipe=("panel","createImage()")
vm.eval("""
let panel=5, owner=5, kind=3, c_triggerControlTypeImage=3, c_invalidDialogControlId=0;
let image=9, k='sample', trace='', live=true, nextID=12;
const c_maxPlayers=1,IntToString=String, table=new Map();
const DataTableValueExists=(_,key)=>table.has(key);
const DataTableGetInt=(_,key)=>table.get(key);
const DataTableGetString=DataTableGetInt;
const DataTableValueRemove=(_,key)=>table.delete(key);
const DataTableSetInt=(_,key,v)=>table.set(key,v);
function DataTableSetString(_,key,msg){
    if(key==="UMS.Block" || key==="UMS.VerifyError")trace+=key;
    else table.set(key,msg);
}
UMSX_Key(k,0,image);
function DialogControlGetDialog(id){if(id<=0)throw Error('invalid getter');return owner;}
function DialogControlGetType(id){if(id<=0)throw Error('invalid getter');return kind;}
function UMS_LoadBool(key){return live;}

function DialogControlDestroy(id){trace+='destroy';}
function UMSX_Control(key,id,save){trace+=save?'save':'apply';}
function createImage(){trace+='create';return nextID;}
function save(){ """+worker_transfer("image",recipe,"UMSX_Control(k,image,true);")+""" }
function prepare(){ """+worker_transfer("image",recipe)+""" }
""")
def run(body,expected):
    result=vm.eval("trace='';"+body+";trace+'#'+image")
    assert result==expected,(body,result)
for change in ["owner=7","kind=1","panel=0"]:
    run("owner=panel=5;kind=3;"+change+";save()", "UMS.Block#9")
    for live in ("true","false"):
        run("live="+live+";prepare()", "UMS.VerifyError#9")
run("owner=panel=5;kind=3;save()", "save#9")
run("prepare()", "destroy#0")
assert vm.eval("!table.has(\"UMS.key.sample\")")
run("prepare()", "#0")
run("live=true;nextID=0;prepare()", "createUMS.VerifyError#0")
run("panel=0;prepare()", "UMS.VerifyError#0")
run("panel=5;nextID=12;owner=7;prepare()", "createUMS.VerifyError#12")
run("owner=5;image=0;prepare()", "createapply#12")
run("prepare()", "apply#12")
print("PASS worker images reject foreign IDs and failed creation before transfer or retirement")

# Reuse the same number for a new image of identical type on the same panel.
vm.eval("UMSX_Key('other',0,image); UMSL47_ForgetControl(image); UMSX_Key('new',0,image)")
assert vm.eval("!table.has('UMS.key.other') && table.get('UMS.key.new')===image")
run("save()", "UMS.Block#12")
run("prepare()", "UMS.VerifyError#12")
run("live=false;prepare()", "UMS.VerifyError#12")
assert vm.eval("table.get('UMS.key.new')===image")
print("PASS recycled image under the same dialog cannot inherit retired slot authority")

from ums_scenario.analysis.ui_factory import worker_images
from ums_scenario.presentation import binding_key

worker="""
void Paint() {
    // 🚀
    gv_root=DialogLastCreated();
    libNtve_gf_CreateDialogItemImage(
        gv_root,64,64,c_anchorCenter,0,0,StringToText(""),"icon.dds",
        c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal);
    /* stamp after the assignment */ gv_icon=DialogControlLastCreated( );
    DialogControlDestroy(gv_icon);
}
"""
patched,recipes=worker_images(worker,"")
verify_worker(patched)
key=binding_key("gv_icon","Control")
assert recipes["gv_icon"][1].startswith("UMSX_libNtve_")
stamped=worker.replace("DialogLastCreated()", 'UMSL47_Claim("A1111111111111111",false,UMSL47_DialogLastCreated())').replace(
    "DialogControlLastCreated( )", f'UMSL47_Claim("{key}",true,UMSL47_DialogControlLastCreated())')
assert worker_images(stamped,"")[1] == recipes
for malformed in (stamped.replace(",true,",",false,"),stamped.replace(f'"{key}"',"Other()")):
    assert not worker_images(malformed,"")[1]
assert f'gv_icon=DialogControlLastCreated( ); UMSX_Key("{key}",0,gv_icon);' in patched
assert f'DialogControlDestroy(gv_icon); UMSX_Key("{key}",0,0);' in patched
for bad in [
    worker.replace("libNtve_", "if (true) libNtve_"),
    worker.replace("gv_icon=", "Wait(0.1,c_timeGame); gv_icon="),
    worker.replace("64,64","RandomInt(1,2),64"),
]:
    assert worker_images(bad,"")== (bad,{})
print("PASS AST binds multiline worker images only within one straight-line creation and assignment")

formatted=worker.replace("DialogControlDestroy(gv_icon);",
    "if (active) { DialogControlDestroy /* comment */ ( (gv_icon) ); }")
patched,recipes=worker_images(formatted,"int gv_icon=c_invalidDialogControlId; int gv_root;")
assert "gv_icon" in recipes and "/* comment */" in patched
verify_worker(patched)
for line in [
    "gv_icon+=1;", "gv_root-=2;", "gv_icon=Other();", "DialogDestroy((gv_root));",
    "UMSX_DialogDestroy(gv_root);", "DialogControlDestroy((gv_icon));",
    "DialogControlDestroyAll(gv_root);", "int gv_icon;",
]:
    extra="void OtherWorker() { "+line+" }"
    assert worker_images(worker,extra)==(worker,{}),line
for line in ["gv_icon+=1;", "gv_root=Other();", "int gv_root;"]:
    bad=worker.replace("gv_root=",line+" gv_root=")
    assert worker_images(bad,"")== (bad,{}),line
for literal in ["Color(1,2)", "Color(1,2,3,4)", "Color(1,2,Other())"]:
    bad=worker.replace("Color(100,100,100)",literal)
    assert worker_images(bad,"")== (bad,{}),literal
assert worker_images(worker,'void F(){ string s="gv_icon+=1;"; }')[1]
print("PASS AST rejects compound writes, shadowing, external retirement and invalid constructor operands")
