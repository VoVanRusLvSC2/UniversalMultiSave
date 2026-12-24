"""Reference the active session's window when resuming a local dialog after a wait."""
from ums_scenario.fields import generate
from ums_scenario.analysis.globals import ScriptState
from ums_scenario.waits import wait_worker
from ums_scenario.compiler.local_panels import rebind

source="""int[3] gv_choose;
trigger gt_setup;
void InitGlobals(){gv_choose[1]=c_invalidDialogControlId;}
bool gt_setup_Func(bool testConds,bool runActions){
    // Variable Declarations
    int lv_box;
    // Variable Initialization
    lv_box=c_invalidDialogId;
    // Actions
    if (!runActions) {return true;}
    DialogCreate(300,100,c_anchorCenter,0,0,true);
    lv_box=DialogLastCreated();
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypePulldown);
    gv_choose[1]=DialogControlLastCreated();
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
"""
scripts=ScriptState()
worker=wait_worker("gt_setup",source.split("runActions){")[1].split("\n}")[0],7,source,
                   staging={},staged_bindings=scripts.staged_bindings)[0]
code,report=generate(source,(),(),expanded=True,transformed=worker,scripts=scripts)
assert "LocalPanel\tgt_setup\tlv_box\tgv_choose[1]" in report,report[:530]
new=rebind(worker,scripts.local_panels)
assert "lv_box=DialogControlGetDialog(gv_choose[1]);" in new and "lv_box=uwData" not in new
assert new.count("DialogCreate(")==worker.count("DialogCreate(")==1
assert "UMS_RegisterDialog(" in code and "Missing dialog parent gv_choose[1]" in code
for bad in [
    source.replace("gv_choose[1]=DialogControlLastCreated();","Wait(1.0,c_timeGame);gv_choose[1]=DialogControlLastCreated();"),
    source+"void F(){gv_choose[1]=0;}",
    source+"void F(int i){gv_choose[i]=0;}",
    source+"void F(){DialogDestroyAll();}",
    source+"void F(){TriggerExecute(gt_setup,true,false);}",
    source.replace("Wait(1.0", "Other(lv_box); Wait(1.0"),
]:
    assert "LocalPanel\t" not in generate(bad,(),(),expanded=True,transformed=worker,scripts=scripts)[1]
print("PASS local startup window binds through the active control after a wait, rejects escaped and ambiguous owners")

import quickjs
import re
panel=re.search(r"bool (UMSF47_Panel\w+)\(bool refresh\) \{.*?\n}",code,re.S)
assert panel
for script,expected in [(worker,100),(new,0)]:
    vm=quickjs.Context()
    body=re.sub(r"(?m)^    (?:int|fixed) ","    let ",script.replace("bool UMSW_Run7","function UMSW_Run7"))
    host=panel[0].replace("bool refresh","refresh").replace("bool UMSF","function UMSF").replace("int host","let host")
    vm.eval("""
        let current,registry,issue,hidden,wrong=0;
        const gv_choose=[0,79],uwStep=[0,1],uwDeadline=[0,0.125],uwDataint1=[0,200];
        const c_triggerControlTypePulldown=8,DialogControlGetType=()=>8;
        const UMS_IsLoading=()=>false,UMSX_Held=()=>false,UMSW_Claim=()=>1,GameGetMissionTime=()=>0;
        const UMSW_Sleep=(slot,d)=>{if(d!==0.125)throw Error('deadline');return true;};
        const DialogControlGetDialog=id=>id===79?current:0,PlayerGroupAll=()=>1;
        const DialogSetVisible=(id,p,v)=>{if(v)throw Error('repeated creation');hidden.push(id);};
        const UMS_RegisterDialog=(key,id)=>registry=id,DataTableSetString=(_,k,v)=>issue=v;
    """+host+body)
    vm.eval("const check="+panel[1]+";")
    assert vm.eval("""
        for(let i=0;i<100;i++){
            current=400+i; hidden=[];registry=0;
            if(!check(true)||registry!==current||!check(false))throw Error('bad binding');
            UMSW_Run7();
            if(hidden.length!==1||hidden[0]!==registry)wrong++;
        }
        current=0;
        if(check(false)||!issue) throw Error('missing parent accepted');
        wrong
    """)==expected
print("PASS stale window ID reproduced x100, new worker updates the current parent once at the saved deadline")
