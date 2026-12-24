"""Anonymous map-init control arrays must have immutable topology and no ID escapes."""
import re
from pathlib import Path
import quickjs

from ums_scenario.fields import dialog_families, generate
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.presentation import binding_key

source="""int[3] gv_tools;
trigger gt_open;
void InitGlobals(){
    int n;
    for(n=0;n<3;n+=1){gv_tools[n]=c_invalidDialogControlId;}
}
bool gt_open_Func(bool testConds,bool runActions){
    if (!runActions) {return true;}
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeButton);
    gv_tools[1]=DialogControlLastCreated();
    libNtve_gf_SetDialogItemText(DialogControlLastCreated(),StringExternal("Buy"),PlayerGroupAll());
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeImage);
    gv_tools[2]=DialogControlLastCreated();
    DialogControlSetPositionRelative(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,gv_tools[1],c_anchorTop,0,0);
    DialogControlSetVisible(gv_tools[2],PlayerGroupAll(),false);
    return true;
}
void gt_open_Init(){
    gt_open=TriggerCreate("gt_open_Func");
    TriggerAddEventMapInit(gt_open);
}
void InitTriggers(){gt_open_Init();}
void InitMap(){InitGlobals();InitTriggers();}
void Change(bool on){
    if(gv_tools[1]==EventDialogControl()){
        DialogControlSetEnabled(gv_tools[1],PlayerGroupSingle(EventPlayer()),on);
    }
}
"""


def build(program,includes=()):
    scripts=ScriptState()
    scripts.include_names.update(includes)
    return generate(program,(),(),expanded=True,scripts=scripts)


code,report=build(source)
assert "StartupSlots\tgv_tools[i0]\tgt_open_Func\t2" in report,report[:850]
assert "Supported\tControl\tgv_tools[i0]" in report
assert "if (!UMSF47_StartupSlots(false))" in code and "if (!UMSF47_StartupSlots(true))" in code
for bad in [
    source.replace("gv_tools[2]=", "gv_tools[1]="),
    source.replace("gv_tools[2]=", "Wait(1.0,c_timeGame);gv_tools[2]="),
    source.replace("DialogSetVisible","Other"),
    source.replace('StringExternal("Buy")','Other()'),
    source+"void F(){InitGlobals();}",
    source+"void F(){DialogControlDestroy(gv_tools[2]);}",
    source+"void F(){DialogDestroyAll();}",
    source+"void F(){gv_tools[1]=gv_tools[2];}",
    source+"void F(){Store(gv_tools[1]);}",
    source+"void F(){TriggerExecute(gt_open,true,false);}",
    source+"void F(){gt_open_Func(true,true);}",
    source+"void F(int gv_tools){}",
    source+"void F(){DialogControlSetVisible(gv_tools[0],PlayerGroupAll(),true);}",
    source+"void DialogControlCreate(int d,int c){}",
]:
    slots={}
    dialog_families(bad,slots=slots)
    assert not slots,slots
for foreign in ("DialogDestroy","gt_open","gv_tools","EventDialogControl"):
    assert "StartupSlots\t" not in build(source,{foreign})[1]
print("PASS fixed control arrays require one non-yielding startup, isolated ownership and immutable slots")

tracked=(Path(__file__).resolve().parents[1]/"mod/Tracked.galaxy").read_text("utf-8-sig")


def as_js(src, name):
    # Only declarations in the fixture need conversion. Execute the actual
    # comparisons, bank key construction, mask checks and flag application.
    match=re.search(r"(?:void|bool|int) "+name+r"\(([^)]*)\) \{(.*?)\n}",src,re.S)
    assert match,name
    args=re.sub(r"\b(?:bool|string|int) ","",match[1])
    body=re.sub(r"\b(?:bool|string|int|playergroup) ","let ",match[2])
    return f"function {name}({args})"+"{"+body+"}"


vm=quickjs.Context()
key=binding_key('gv_tools[i0]','Control')
vm.eval('const KEY="'+key+'";')
vm.eval("""
let gv_tools=[0,5,6],record={},journal={},issue='',flags={},parent={},kinds={},reject=false;
const c_invalidDialogControlId=0,c_triggerControlTypeButton=1,c_triggerControlTypeImage=2,c_maxPlayers=16;
const c_playerTypeUser=1,c_playerStatusActive=1,PlayerType=p=>[1,3,7].includes(p)?1:0,PlayerStatus=()=>1;
const DataTableSetString=(_,k,v)=>issue=v,DataTableGetString=()=>issue,IntToString=String;
const UMS_LoadInt=k=>record[k]??0,UMS_SaveInt=(k,v)=>record[k]=v;
const UMSX_StandardControl=id=>id in kinds,DialogControlGetType=id=>kinds[id],DialogControlGetDialog=id=>parent[id];
const DataTableValueExists=(_,k)=>k in journal,PlayerGroupSingle=p=>p;
const stamp=(id,p,f)=>"UMS.ui."+id+"."+p+f;
const DialogControlIsVisible=(id,p)=>flags[stamp(id,p,"V")],DialogControlIsEnabled=(id,p)=>flags[stamp(id,p,"E")];
function set(id,p,f,on){if(!reject){journal[stamp(id,p,f)]=1;flags[stamp(id,p,f)]=on;}}
const UMSX_DialogControlSetVisible=(id,p,v)=>set(id,p,"V",v);
const UMSX_DialogControlSetEnabled=(id,p,v)=>set(id,p,"E",v);
function move(n){
    gv_tools=[0,n,n+1];parent={[n]:n+20,[n+1]:n+20};kinds={[n]:1,[n+1]:2};
    journal={};flags={};issue="";
}
""")
for name in ("UMSF47_StartupSlot","UMSF47_StartupSlots"):
    vm.eval(as_js(code,name))
for name in ("UMSX_UIFlags","UMSX_Mismatch","UMSX_ApplyFlags"):
    vm.eval(as_js(tracked,name))
vm.eval("""
for(let i=0;i<100;i++){
    move(i*10+5);
    record={};
    if(!UMSF47_StartupSlots(true)) throw Error(issue);
    for(let n of [1,2]) for(let p of [1,3,7]){
        let id=gv_tools[n],k=KEY+"_"+n+"u"+p;
        if(i!==0) { set(id,p,"V",(i+p+n)%3===1);set(id,p,"E",(i+n)%2===0); }
        record[k+"Flags"]=UMSX_UIFlags(id,p);
        record[k+"Type"]=kinds[id]+1;
    }
    move(i*10+1005);
    if(!UMSF47_StartupSlots(false)) throw Error(issue);
    for(let n of [1,2]) for(let p of [1,3,7]){
        let dest=({1:7,3:1,7:3})[p],id=gv_tools[n],k=KEY+"_"+n+"u"+p;
        let f=record[k+"Flags"];
        set(id,dest,"V",!(f&1));set(id,dest,"E",!(f&4));
        UMSX_ApplyFlags(k,id,dest,f);
        if(UMSX_UIFlags(id,dest)!==f || issue) throw Error(issue||"wrong seat");
        set(id,dest,"V",!(f&1));
        if(UMSX_UIFlags(id,dest)==f) throw Error("next change lost");
    }
}
const saved={...record};
function bad(edit){
    move(10);record={...saved};edit();
    if(UMSF47_StartupSlots(false)||!issue) throw Error("invalid slot accepted");
}
bad(()=>parent[11]++);
bad(()=>kinds[11]=1);
bad(()=>gv_tools[1]=0);
bad(()=>gv_tools[2]=gv_tools[1]);
bad(()=>gv_tools[0]=10);
bad(()=>delete record[KEY+"_1Seats47"]);
bad(()=>delete record[KEY+"_1u7Flags"]);
bad(()=>record[KEY+"_2u3Type"]=1);
bad(()=>record[KEY+"_2u1Flags"]=16);
move(20);reject=true;
UMSX_ApplyFlags("broken",20,1,10);
if(!issue) throw Error("missed rejected write");
""")
print("PASS startup slots x100 across new native handles and three seats, wrong host, type, mask and rejected writes detected")
