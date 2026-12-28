"""An inferred shared host may disappear only with its entire sibling roster."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_shared_ui, tokens, pairs
from ums_scenario.fields import generate

source = """
trigger gt_Init;
int gv_note;
int[17] gv_button;
int[17] gv_shade;
bool Boot(bool testIt,bool runIt){
    playergroup group;
    int i;
    if (!runIt) {return true;}
    DialogCreate(800,600,c_anchorCenter,0,0,true);
    DialogSetFullscreen(DialogLastCreated(),true);
    libNtve_gf_CreateDialogItemButton(DialogLastCreated(),50,50,c_anchorCenter,0,0,StringToText(""),StringExternal("T"),"");
    group=PlayerGroupAll();
    i=-1;
    while(true) {
        i=PlayerGroupNextPlayer(group,i);
        if (i<0) {break;}
        gv_button[i]=DialogControlLastCreated();
    }
    libNtve_gf_CreateDialogItemLabel(DialogLastCreated(),800,75,c_anchorRight,-215,150,StringExternal("Initial"),ColorWithAlpha(0,0,0,0),false,2.0);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),false);
    gv_note=DialogControlLastCreated();
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),200,50,c_anchorTopLeft,50,50,StringToText(""),"bg.dds",c_triggerImageTypeNormal,true,Color(100,100,100),c_triggerBlendModeNormal);
    DialogControlSetFullDialog(DialogControlLastCreated(),PlayerGroupAll(),true);
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
    group=PlayerGroupAll();
    i=-1;
    while(true) {
        i=PlayerGroupNextPlayer(group,i);
        if (i<0) {break;}
        gv_shade[i]=DialogControlLastCreated();
    }
    DialogCreate(1,1,c_anchorCenter,0,0,true);
    return true;
}
void Show(){DialogControlSetVisible(gv_note,PlayerGroupSingle(2),true);}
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
assert report.count("DerivedArt50\tControl\t")==2, report[:1400]
assert audit(code,report)==4

for old, new in [
    ('UMSF50_OverlayImage(k,p,false)', 'true'),
    ('UMS_LoadInt(k+"full")!=2', 'false'),
    ('UMSX_DialogDestroy(', 'Other('),
    ('candidate=DialogControlGetDialog(gv_note)', 'candidate=7'),
]:
    assert old in code
    try:
        audit(code.replace(old, new), report)
    except ValueError:
        continue
    raise AssertionError(old)

rows = report.splitlines()
layers = [i for i,row in enumerate(rows) if row.startswith("SharedFactory\tControl\t")]
rows[layers[0]], rows[layers[1]] = rows[layers[1]], rows[layers[0]]
try:
    audit(code, "\n".join(rows))
except ValueError as exc:
    assert "layer order" in str(exc)
else:
    raise AssertionError("Reordered layers accepted")

for edit in ("Opaque(gv_note);", "DialogControlDestroy(gv_shade[2]);", "gv_note=0;"):
    _, unsafe = generate(source + "void Foreign(){"+edit+"}",(),(),expanded=True)
    assert "DerivedArt50" not in unsafe, edit

import quickjs
from widget_vm48 import install
from ums_scenario.presentation import binding_key

vm = quickjs.Context()
host = next(row.split("\t")[2].split("[")[0] for row in report.splitlines()
            if row.endswith("\tDerived parent"))
vm.eval(f"let {host}=[0];")
vm.eval("""
let gv_note=6,gv_button=Array(17).fill(-1),gv_shade=Array(17).fill(-1),gt_Init=1;
gv_button[1]=gv_button[3]=5;gv_shade[1]=gv_shade[3]=7;
let bank={},errors=[],serial=10,removed=0,owners=new Map([[5,4],[6,4],[7,4]]);
const c_anchorCenter=0,c_anchorRight=1,c_anchorTopLeft=2,c_invalidDialogId=-1,c_invalidDialogControlId=-1;
const c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0,c_maxPlayers=4;
const UMS_LoadInt=k=>bank[k]||0,UMS_LoadBool=k=>!!bank[k],UMS_LoadString=k=>bank[k]||"";
const UMS_LoadReal=UMS_LoadInt,UMS_SaveInt=(k,v)=>bank[k]=v,UMS_SaveBool=UMS_SaveInt,UMS_SaveString=UMS_SaveInt;
const IntToString=String,TriggerGetFunction=()=>"Boot",StringToText=String,StringExternal=String;
const Color=()=>0,ColorWithAlpha=()=>0,PlayerGroupAll=()=>1;
const UMSF49_SharedButton=()=>true,UMSF49_ArtworkLabel=()=>true,UMSF49_ArtworkImage=()=>true;
const UMSF49_WindowRecord=()=>true,libA55E0401_gf_GuiGet=()=>"1 absolute";
const DialogControlGetDialog=id=>owners.get(id)||0,DialogCreate=()=>++serial;
function child(host){if(host<=0)throw Error("bad host");owners.set(++serial,host);return serial;}
const UMSX_libNtve_gf_CreateDialogItemButton=child,UMSX_libNtve_gf_CreateDialogItemImage=child;
const UMSX_libNtve_gf_CreateDialogItemLabel=child;
function DialogControlDestroy(id){if(!owners.delete(id))throw Error("double removal")}
function UMSX_DialogDestroy(id){if(owners.size||id<=0)throw Error("early removal");removed++}
function DataTableSetString(_,k,v){errors.push([k,v])}
function UMSX_Control(k,p,save){
 if(!save)return;
 bank[k+"Seats48"]=11;
 for(const seat of [1,3]){
  const sub=k+"u"+seat;
  bank[sub+"Prop"]=7168;bank[sub+"full"]=2;
  for(const field of ["HasImage","HasC","F"]) bank[sub+field]=true;
 }
}
const noop=()=>{},UMSX_StockPosition47=noop,UMS_RegisterControl=noop,UMSL47_ForgetControl=noop;
const DialogControlSetVisible=noop,DialogSetVisible=noop,DialogSetFullscreen=noop,UMS_RegisterDialog=noop;
const UMSX_DialogControlSetVisible=noop,UMSX_DialogControlSetFullDialog=noop,UMSX_DialogControlFadeTransparency=noop;
""")
stream = list(tokens(code))
ends = pairs(stream)
for i,t in enumerate(stream[:-2]):
    if not (t.text.startswith(("UMSF47_Shared","UMSF48_Owner","UMSF47_Probe","UMSF49_SharedWindow"))
            or t.text in {"UMS_AutoPrepareFields","UMS_AutoSave","UMS_AutoCheckFields","UMSF50_OverlayImage"}):
        continue
    if stream[i-1].text in {"int","bool","void"}:
        brace=ends[i+1]+1
        install(vm,code[stream[i-1].start:stream[ends[brace]].end])
vm.eval('const image="'+binding_key("gv_shade[i0]","Control")+'";')
vm.eval("""
UMS_AutoSave();
const saved={...bank};
owners.set(gv_note,99);
if(UMS_AutoCheckFields(false,true)||owners.size!==3)throw Error("mixed owners accepted");
owners.set(gv_note,4);
for(const field of ["HasImage","HasC","F","full","Prop"]){
 delete bank[image+"u3"+field];
 if(UMS_AutoCheckFields(false,true)||owners.size!==3)throw Error("accepted missing "+field);
 bank={...saved};
}
errors=[];
gv_button.fill(-1);gv_shade.fill(-1);gv_note=-1;owners.clear();
UMS_AutoSave();
const empty={...bank};
for(let i=0;i<100;i++){
 bank={...saved};
 if(!UMS_AutoCheckFields(false,true))throw Error("invalid saved family "+JSON.stringify(errors));
 UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
 if(owners.size!==3 || new Set(owners.values()).size!==1 || !owners.has(gv_note) ||
    !owners.has(gv_button[1]) || !owners.has(gv_shade[1]) || gv_shade[1]!==gv_shade[3])throw Error("family split");
 bank={...empty};
 if(!UMS_AutoCheckFields(false,true))throw Error("invalid empty family");
 UMS_AutoPrepareFields(); UMS_AutoPrepareFields();
 if(errors.length||owners.size||removed!==i+1)throw Error("retirement "+JSON.stringify(errors));
}
""")
print("PASS inferred overlay family, conflicting owners, missing image properties and 100 repeated rollbacks")
