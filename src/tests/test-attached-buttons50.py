"""A shared button suffix follows an independent label loop in the same window."""
import sys
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

source = """
trigger gt_Init;
trigger gt_vote;
int[17] gv_labels;

int gv_box;

int[17] gv_title;
bool Boot(bool testIt,bool runIt){
    playergroup group;
    int i;
    if (!runIt) {return true;}
    DialogCreate(800,600,c_anchorCenter,0,0,true);
    gv_box=DialogLastCreated();
    group=PlayerGroupAll();
    i=-1;
    while(true) {
        i=PlayerGroupNextPlayer(group,i);
        if (i<0) {break;}
        libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),100,24,c_anchorTop,0,0,StringToText(""),Color(100,100,100),false,1.0);
        gv_labels[i]=DialogControlLastCreated();
    }
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),50,50,c_anchorCenter,0,0,StringToText(""),StringExternal("T"),"");
    group=PlayerGroupAll();
    i=-1;
    while(true) {
        i=PlayerGroupNextPlayer(group,i);
        if (i<0) {break;}
        gv_title[i]=DialogControlLastCreated();
    }
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    return true;
}
bool Click(bool testIt,bool runIt){
    if(EventDialogControl()==gv_title[EventPlayer()]) {return true;}
    return false;
}
void InitTrigger(){
 gt_vote=TriggerCreate("Click");
 TriggerAddEventDialogControl(gt_vote,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitGlobals(){}
void InitMap(){InitGlobals();InitTrigger();}
"""


def audit(code, report):
    stream = list(tokens(code))
    return verify_shared_ui(stream,pairs(stream),report.splitlines())


code, report = generate(source,(),(),expanded=True)
assert audit(source+code,report)==1
assert "AttachedButton50\tControl\tgv_title[i0]\tgv_box\tgv_labels[i0]" in report

from ums_scenario.presentation import binding_key
from ums_scenario.verification.click_routes import verify_click_routes

batch=source[source.index("    libNtve_gf_CreateDialogItemButton"):source.index("    DialogCreate(1,1")]
multi=source.replace("int[17] gv_title;", "int[17] gv_title; int[17] gv_next;")
multi=multi.replace(batch,batch+batch.replace("gv_title","gv_next"))
multi=multi.replace("if(EventDialogControl()==gv_title[EventPlayer()]) {return true;}", """
    int selected;
    if(EventDialogControl()==gv_title[EventPlayer()] || EventDialogControl()==gv_next[EventPlayer()]) {}
    selected=EventDialogControl();
    if(selected==gv_title[EventPlayer()]){return true;}
    else if(selected==gv_next[EventPlayer()]){return false;}""")
body,proof=generate(multi,(),(),expanded=True)
assert proof.count("AttachedButton50\t")==2, proof
assert audit(multi+body,proof)==2
stream=list(tokens(multi+body))
assert verify_click_routes(stream,pairs(stream),proof.splitlines())==2
key=binding_key("gv_box","Dialog")
for before,after in [(key+"Live",key+"Missing"), ("UMSX_UI"+key,"WrongBuilder"),
                     ("UMSL47_ForgetControl(p);",""), ("UMSF49_SharedButton(k,p,false)","true")]:
    assert before in body
    try:
        audit(multi+body.replace(before,after),proof)
    except ValueError:
        continue
    raise AssertionError(before)
for before,after in [
    ("gv_next[i]=", "gv_next[0]="),
    ("selected=EventDialogControl();","selected=EventDialogControl(); Wait(1,c_timeGame);"),
    ("gv_box=DialogLastCreated();","gv_box=DialogLastCreated();Escape(gv_box);"),
    ("    DialogCreate(1,1", "    Opaque(); DialogCreate(1,1"),
    ("gv_next[EventPlayer()]){return false;", "gv_next[1]){return false;"),
    ("    return true;\n}", "    DialogControlDestroy(gv_next[1]); return true;\n}"),
]:
    assert before in multi
    _, changed=generate(multi.replace(before,after),(),(),expanded=True)
    assert "AttachedButton50" not in changed, after
print("PASS ordered attached stock buttons, alias routes and incomplete family rejection")

# Exercise emitted order and aliases. The independent label and native
# property codecs have their own tests. Here their doubles record order.
import quickjs
from widget_vm48 import install

vm=quickjs.Context()
vm.eval("""
let gv_box=5,gv_title=Array(17).fill(-1),gv_next=Array(17).fill(-1),gv_labels=Array(17).fill(-1);
let owners=new Map([[7,5],[9,5]]),gt_Init=1,gt_vote=2;
let c_anchorCenter=0,c_triggerControlTypeLabel=3,c_invalidDialogControlId=-1;
let bank={},errors=[],serial=10,prepared=0;
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_SaveString(k,v){bank[k]=v}
function UMS_SaveBool(k,v){bank[k]=v}
function UMS_LoadBool(k){return !!bank[k]}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadString(k){return bank[k]||""}
function TriggerGetFunction(t){return t===1?"Boot":"Click"}
function DialogControlGetDialog(id){return owners.get(id)||0}
function UMSX_Control(){}
function UMSX_StockPosition47(){}
function UMS_RegisterControl(){}
function UMSL47_ForgetControl(){}
function UMSF48_LiveOwner(){return true}
function UMSF48_SaveRaw(){return true}
function UMSF48_CheckRaw(){return true}
function UMSF48_PrepareRaw(k,id,parent){
    if(parent<=0)throw Error("label before window");
    prepared++; return id;
}
function UMSF50_BuilderSurface(){return true}
function UMSF49_Built(){return true}
function DialogControlDestroy(id){if(!owners.delete(id))throw Error("double release")}
function UMSX_UI@key(){gv_box=++serial}
function UMSX_libNtve_gf_CreateDialogItemButton(parent){
    if(prepared!==17 || parent<=0) throw Error("button before label");
    owners.set(++serial,parent);return serial;
}
function StringToText(s){return s}
function IntToString(s){return String(s)}
function StringExternal(s){return s}
function DataTableSetString(_,k,v){errors.push([k,v])}
function UMSF49_SharedButton(){return true}
""".replace("@key",key))
stream=list(tokens(body))
ends=pairs(stream)
for i,t in enumerate(stream[:-2]):
    if (t.text.startswith(("UMSF47_Shared","UMSF48_Owner")) or
            t.text in {"UMS_AutoPrepareFields","UMS_AutoSave","UMS_AutoCheckFields"}):
        if stream[i-1].text in {"int","bool","void"}:
            install(vm,body[stream[i-1].start:stream[ends[ends[i+1]+1]].end])
vm.eval("""
gv_title[1]=gv_title[12]=7;
gv_next[1]=gv_next[12]=9;
UMS_AutoSave();
for(let i=0;i<100;i++){
    if(i%2===0){gv_title.fill(-1);gv_next.fill(-1);gv_box=-1;owners.clear()}
    if(!UMS_AutoCheckFields(false,true))throw Error("preflight");
    prepared=0;
    UMS_AutoPrepareFields();
    if(owners.size!==2 || gv_title[1]>=gv_next[1] || gv_title[1]!==gv_title[12] ||
       gv_next[1]!==gv_next[12] || owners.get(gv_next[1])!==gv_box || errors.length)
       throw Error("broken roster");
}
""")
second=binding_key("gv_next[i0]","Control")
assert not vm.eval(f'bank["{second}Slots47"]=3; UMS_AutoCheckFields(false,true)')
assert vm.eval("owners.size===2")
print("PASS 100 ordered attachment transfers and inconsistent mask rejection")
