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
assert "Supported\tDialog\tgv_box\tClosed shared window." in report
assert "SharedRetire49\tDialog\tgv_box\tBoot\t1" in report
for original, change in (
    ("int membership)", "string membership)"),
    ("int membership)", "intmembership)"),
    ("UMSL47_ForgetControl(p);", ""),
    ("UMSX_DialogDestroy(", "Other("),
    ("UMSF49_VerifyWindow(key,id)", "true"),
    ('Slots47")>1', 'Slots47")>2'),
    ("UMSF49_SharedButton(k,p,false)", "true"),
):
    assert original in code
    try:
        audit(code.replace(original,change),report)
    except ValueError:
        continue
    raise AssertionError(original)

try:
    audit(code + "\nvoid UMSF49_SharedWindowSpoof() {}\n", report)
except ValueError:
    pass
else:
    raise AssertionError("an undeclared shared validator escaped the packed check")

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

for unsafe in (
    source.replace("gv_box", "phase"),
    source.replace("    DialogCreate(1,1", "    Opaque(); DialogCreate(1,1"),
    source.replace("    DialogCreate(1,1", "    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel); DialogCreate(1,1"),
):
    assert "SharedRetire49" not in generate(unsafe,(),(),expanded=True)[1]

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
function UMS_SaveBool(k,v){bank[k]=v}
function UMS_LoadBool(k){return !!bank[k]}
let dropped=0, shown=2;
function UMS_RegisterDialog(){}
function UMSX_DialogDestroy(id){
    if(owners.size || id<=0)throw Error("parent released before its child");
    dropped++;
}
const StringWord=(s,i)=>s.split(" ")[i-1]||"", StringToInt=Number, StringToFixed=Number;
const StringLength=s=>s.length, StringSub=(s,a,b)=>s.slice(a-1,b), StringFind=(s,v)=>s.indexOf(v)+1;
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="test",UMSX_BankKeyExists=()=>true;
const libA55E0401_gf_GuiGet=k=>k.startsWith("imgdialog_")?"":k.startsWith("layoutdialog_")?"0 absolute":
    "2 1 800 600 0 0 0 0 1 0 0 0 0 1";
const DialogIsFullscreen=()=>false,DialogGetWidth=()=>800,DialogGetHeight=()=>600;
const DialogGetRelativeDialog=()=>0,DialogGetOffsetX=()=>0,DialogGetOffsetY=()=>0,DialogGetAnchor=()=>0;
const DialogIsEnabled=()=>true, DialogGetTransparency=()=>0,DialogIsImageVisible=()=>true;
const DialogGetImage=()=>"",DialogGetRenderPriority=()=>0,DialogGetChannel=()=>0;
const DialogIsOffscreen=()=>false,DialogIsModal=()=>true,c_maxPlayers=3;
const UMSX_OverlayIndex=()=>1,UMS_GetMappedPlayer=p=>3-p,PlayerType=()=>1,PlayerStatus=()=>1;
const c_playerTypeUser=1,c_playerStatusActive=1,IntToString=String;
const UMSX_WindowVisibility=(id,o,p)=>id===gv_box && p===shown;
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
    if not (t.text.startswith(("UMSF47_Shared","UMSF48_Owner","UMSF49_SharedWindow")) or
            t.text in {"UMS_AutoPrepareFields","UMS_AutoSave","UMS_AutoCheckFields","UMSF49_WindowRecord","UMSF49_VerifyWindow"}):
        continue
    if stream[i-1].text not in {"int","bool","void"}:
        continue
    start = ends[i+1]+1
    install(vm,code[stream[i-1].start:stream[ends[start]].end])
guard = "UMSF49_SharedWindow" + binding_key("gv_box", "Dialog")
vm.eval("const checkWindow="+guard+";")
vm.eval("""
gv_title[1]=gv_title[12]=7;
UMS_AutoSave();
let saved={...bank};
for (let i=0;i<100;i++){
    flag=false;
    if(i%2===0){gv_title.fill(-1);gv_box=-1;owners.clear()}
    if(!UMS_AutoCheckFields(false,true)) throw Error("preflight");
    UMS_AutoPrepareFields();
    if(!checkWindow(3,gv_box,1))throw Error("mapped window verification");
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

# Loading before the startup family must reclaim the later window exactly
# once, even if the second load encounters explicit invalid handles.
vm.eval("""
owners.clear();gv_title.fill(-1);
for (const empty of [0,-1]){
    gv_box=empty;
    UMS_AutoSave();
    const earlier={...bank},count=dropped;
    bank={...saved};
    UMS_AutoPrepareFields();
    if(gv_box<=0 || owners.size!==1)throw Error("missing recreation");
    shown=1;
    if(checkWindow(3,gv_box,1)||errors.pop()[0]!=="UMS.VerifyError")throw Error("wrong audience");
    shown=2;
    bank=earlier;
    if(!UMS_AutoCheckFields(false,true))throw Error("early preflight");
    UMS_AutoPrepareFields();
    UMS_AutoPrepareFields();
    if(dropped!==count+1 || gv_box!==empty || owners.size || gv_title.some(x=>x>0))
        throw Error("future window leak");
}
""")
print("PASS scalar host retirement order, zero/invalid sentinels and swapped viewer visibility")
