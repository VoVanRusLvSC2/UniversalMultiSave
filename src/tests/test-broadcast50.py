"""One native button shared by all players in an independently named window."""
import sys
from pathlib import Path

sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate
from ums_scenario.frontend.recovery_ast import index

source = """
trigger gt_Init;

int gv_box;

int[17] gv_title;
bool Boot(bool testIt,bool runIt){
    playergroup group;
    int i;
    if (!runIt) {return true;}
    DialogCreate(800,600,c_anchorCenter,0,0,true);
    gv_box=DialogLastCreated();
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
void InitTrigger(){
 gt_Init=TriggerCreate("Boot");
 TriggerAddEventMapInit(gt_Init);
}
void InitMap(){InitTrigger();}
"""


def audit(code, report):
    stream = list(tokens(code))
    return verify_shared_ui(stream,pairs(stream),report.splitlines())


code, report = generate(source,(),(),expanded=True)
assert "BroadcastButton50\tControl\tgv_title[i0]\tgv_box" in report
assert "Supported\tControl\tgv_title[i0]" in report
assert audit(code,report)==2
for original, change in (
    ("UMSL47_ForgetControl(p);", ""),
    ('Slots47")>1', 'Slots47")>2'),
    ("UMSF49_SharedButton(k,p,false)", "true"),
):
    assert original in code
    try:
        audit(code.replace(original,change),report)
    except ValueError:
        continue
    raise AssertionError(original)

for original, change in (
    ("i=-1;", "i=0;"),
    ("gv_title[i]=", "gv_title[0]="),
    ("gv_title[i]=", "Wait(0.1,c_timeGame); gv_title[i]="),
    ("TriggerAddEventMapInit(gt_Init);", "TriggerAddEventMapInit(gt_Init); TriggerAddEventMapInit(gt_Init);"),
    ("    return true;", "    Transfer(gv_box); return true;"),
    ("    return true;", "    DialogControlDestroy(gv_title[2]); return true;"),
    ("    return true;", "    gv_title[1]=0; return true;"),
):
    assert original in source
    _, changed = generate(source.replace(original,change),(),(),expanded=True)
    assert "BroadcastButton50" not in changed, change

text = "// 🌌\n" + source
site, = index(text)["widgets"]["broadcasts"]
assert text[site["start"]:site["stop"]].strip()=="DialogControlLastCreated()"
print("PASS shared scalar owner, slot preflight, retirement, listener and cursor rejection")

# Anonymous windows require consensus among siblings, including the
# preflight before the derived parent slot has been refreshed.
anonymous, proof = generate(source.replace("    gv_box=DialogLastCreated();",""),(),(),expanded=True)
assert "BroadcastButton50" in proof and audit(anonymous,proof)==2
try:
    audit(anonymous.replace("owner=UMSF47_Probe","owner=Wrong"),proof)
except ValueError:
    pass
else:
    raise AssertionError("Missing live owner probe")

import quickjs
from widget_vm48 import install
from ums_scenario.presentation import binding_key

vm = quickjs.Context()
vm.eval("""
let gv_box=5,gv_title=Array(17).fill(-1),owners=new Map([[7,5]]),gt_Init=1;
let c_anchorCenter=0,c_invalidDialogId=-1,c_invalidDialogControlId=-1;
let bank={},errors=[],serial=10,removed=0,flag=true;
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_SaveString(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadString(k){return bank[k]||""}
function TriggerGetFunction(){return "Boot"}
function DialogControlGetDialog(id){return owners.get(id)||0}
function UMSX_Control(k,p,save){if(save)bank[k]=flag;else flag=bank[k]}
function UMSX_StockPosition47(){}
function UMS_RegisterControl(){}
function UMSL47_ForgetControl(){}
function DialogControlDestroy(id){if(!owners.delete(id))throw Error("double release");removed++}
function DialogCreate(){return ++serial}
function UMSX_libNtve_gf_CreateDialogItemButton(parent){owners.set(++serial,parent);return serial}
function StringToText(s){return s}
function StringExternal(s){return s}
function DataTableSetString(_,k,v){errors.push([k,v])}
function DialogSetVisible(){}
function PlayerGroupAll(){return 0}
function UMSF49_SharedButton(){return true}
""")
stream = list(tokens(code))
ends = pairs(stream)
for i,t in enumerate(stream[:-2]):
    if not (t.text.startswith(("UMSF47_Shared","UMSF48_Owner")) or
            t.text in {"UMS_AutoPrepareFields","UMS_AutoSave","UMS_AutoCheckFields"}):
        continue
    if stream[i-1].text not in {"int","bool","void"}:
        continue
    start = ends[i+1]+1
    install(vm,code[stream[i-1].start:stream[ends[start]].end])
vm.eval("""
gv_title[1]=gv_title[12]=7;
UMS_AutoSave();
let saved={...bank};
for (let i=0;i<100;i++){
    flag=false;
    if(i%2===0){gv_title.fill(-1);gv_box=-1;owners.clear()}
    if(!UMS_AutoCheckFields(false,true)) throw Error("preflight");
    UMS_AutoPrepareFields();
    if(gv_title[1]<=0 || gv_title[1]!==gv_title[12] || gv_title[2]!==-1 ||
       owners.size!==1 || owners.get(gv_title[1])!==gv_box || !flag) throw Error("lost shared slot");
    flag=false;
}
""")
assert vm.eval("errors.length")==0
slot=binding_key("gv_title[i0]","Control")+"Slots47"
assert not vm.eval(f'bank["{slot}"]=1; UMS_AutoCheckFields(false,true)')
assert vm.eval("owners.size===1 && removed===0")
assert vm.eval("""
bank={...saved};
owners.set(gv_title[1],99);
!UMS_AutoCheckFields(false,true) && owners.size===1
""")
print("PASS 100 generated slot transfers, recreated owners, orphan masks and foreign parents")
