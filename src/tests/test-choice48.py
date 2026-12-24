"""Prove a complete startup list family and check its saved rows before replacing UI."""
import re
import quickjs
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.waits import wait_worker

source="""int[3] gv_tools;
trigger gt_setup;
void InitGlobals(){gv_tools[1]=c_invalidDialogControlId;}
bool gt_setup_Func(bool testConds,bool runActions){
    // Variable Declarations
    int lv_box;
    int i;
    // Variable Initialization
    lv_box=c_invalidDialogId;
    // Actions
    if (!runActions) {return true;}
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    lv_box=DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
    gv_tools[1]=DialogControlLastCreated();
    i=1;
    for (;i<=2;i+=1) {
        DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Choice"));
    }
    DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeLabel);
    gv_tools[2]=DialogControlLastCreated();
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_tools[1],c_anchorBottom,0,0);
    Wait(1.0,c_timeGame);
    DialogSetVisible(lv_box,PlayerGroupAll(),false);
    return true;
}
void gt_setup_Init(){
    gt_setup=TriggerCreate("gt_setup_Func");
    TriggerAddEventMapInit(gt_setup);
}
void InitTriggers(){gt_setup_Init();}
void InitMap(){InitGlobals();InitTriggers();}
int Count(int id,int p){return DialogControlGetSelectedItem(id,p);}
int Tally(int p){return Count(gv_tools[1],p);}
"""
def build(program):
    state=ScriptState()
    worker=wait_worker("gt_setup",source.split("runActions){")[1].split("\n}")[0],7,source,
                       staging={},staged_bindings=state.staged_bindings)[0]
    return generate(program,(),(),expanded=True,transformed=worker,scripts=state)

code,report=build(source)
assert "ChoiceRows\tgv_tools[i0]\t1" in report and "Supported\tControl\tgv_tools[i0]" in report,report[:520]
assert "gv_tools[2],gv_tools[1],c_triggerControlTypeLabel" in code
for bad in [
    source.replace('StringExternal("Choice")','ReadUnknown()'),
    source.replace("return DialogControlGetSelectedItem","Store(id); return DialogControlGetSelectedItem"),
    source.replace("gv_tools[2]=","Wait(1.0,c_timeGame);gv_tools[2]="),
    source+"void F(int i){gv_tools[i]=0;}",
    source+"void F(){Send(gv_tools[2]);}",
    source.replace("i+=1","i+=Run()"),
    source.replace("DialogControlLastCreated(),PlayerGroupAll(),StringExternal", "gv_tools[1],PlayerGroupAll(),StringExternal"),
    source.replace("DialogControlAddItem(","Other("),
    source.replace("c_triggerControlTypeLabel","c_triggerControlTypeEditBox"),
    source.replace("gv_tools[2]=", "gv_tools[1]="),
]:
    assert "ChoiceRows\t" not in build(bad)[1],bad
print("PASS startup menus require a closed label, pure row producer and read-only tally helper")

vm=quickjs.Context()
body=code.split("bool UMSF48_Choice(string key,int id,bool save) {")[1].split("\n}")[0]
vm.eval("""
let error="",bad=false,bank={},journal={};
const c_maxPlayers=4,c_playerTypeUser=1,c_playerStatusActive=1,PlayerType=()=>1,PlayerStatus=()=>1;
const DataTableSetString=(_,k,v)=>error=v,DataTableValueExists=(_,k)=>k in journal,DataTableGetInt=(_,k)=>journal[k];
const UMSX_ListKey=(id,p)=>p+".",DialogControlGetItemCount=()=>2,IntToString=String;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec="",UMSX_BankKeyExists=(_,s,k)=>k in bank;
const UMS_LoadInt=k=>bank["I"+k]??0,UMS_LoadBool=k=>bank["B"+k]??false;
function UMSX_ListValid(key,count){for(let j=1;j<=count;j++)if(!("NameT"+key+"L"+j in bank))return false;return true;}
function validate(key,id,save){
"""+re.sub(r"\b(?:int|string) ","let ",body)+"\n}")
vm.eval("""
for(let i=0;i<100;i++){
 bank={IhostSeats47:15};journal={};error="";
 for(let p=1;p<=3;p++){
    let k="hostu"+p;
    journal[p+"."]=2;journal[p+".1"]="";journal[p+".2"]="second";
    bank["I"+k+"List"]=3;bank["I"+k+"Selected"]=(p+i)%3;
    bank["NameT"+k+"L1"]="";bank["NameT"+k+"L2"]="second";
    bank["B"+k+"HasT"]=true;bank["NameT"+k+"T"]="";
 }
 if(!validate("host",i,true)||!validate("host",i,false)||error)throw Error(error);
 for(let k of ["Ihostu2Selected","NameThostu1T","NameThostu3L2","Ihostu1List"]){
    error="";let v=bank[k];delete bank[k];
    if(validate("host",i,false)||!error)throw Error(k);
    bank[k]=v;
 }
 delete journal["3.1"];
 if(validate("host",i,true))throw Error("missing mirror");
}
""")
print("PASS 100 menu preflights across three seats including blank labels, zero votes, lost rows, selections and tooltips")

import sys
from pathlib import Path
from ums_scenario.compiler.local_panels import rebind
from ums_scenario.analysis.actions import route_observers
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from check_compiled import verify_choices, tokens, pairs

state=ScriptState()
worker=wait_worker("gt_setup",source.split("runActions){")[1].split("\n}")[0],7,source,
                   staging={},staged_bindings=state.staged_bindings)[0]
adapter,review=generate(source,(),(),expanded=True,transformed=worker,scripts=state)
packed=route_observers(rebind(worker,state.local_panels))+"\n"+adapter
def audit(s):
    stream=list(tokens(s))
    return verify_choices(stream,pairs(stream),review.splitlines())
assert audit(packed)==1
for old,new in [
    ('UMSX_DialogControlAddItem(', 'DialogControlAddItem('),
    ('UMSF48_Choice("','UMSF48_Choice("wrong'),
    ("UMSF47_StartupSlots(false)","UMSF47_StartupSlots(true)"),
    ("lv_box=DialogControlGetDialog(gv_tools[1])","lv_box=1"),
    ("host=DialogControlGetDialog(gv_tools[1])","host=DialogControlGetDialog(gv_tools[2])"),
    ("UMSX_Control(k,gv_tools[i0],false)","UMSX_Control(k,gv_tools[2],false)"),
]:
    assert old in packed,old
    try:
        audit(packed.replace(old,new))
    except ValueError:
        continue
    raise AssertionError(old)
print("PASS packed menu audit rejects corrupted parent, resumed local, journal, slot key and restore routes")
