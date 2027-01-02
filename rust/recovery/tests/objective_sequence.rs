//! Execute the emitted journal against a deterministic handle allocator.
//! Engine text and player routing are covered by the existing goal codec.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn overwritten_goals_rebind_by_birth_and_validate_before_destroy() {
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/GoalJournal140.galaxy"),
        &[
            "UMSG140_Publish",
            "UMSG140_Clear",
            "UMSG140_Index",
            "UMSG140_Resolve",
            "UMSG140_Valid",
            "UMSG140_Check",
            "UMSG140_Save",
            "UMSG140_Load",
        ],
    );
    script.push_str(
        r#"
const ug140Ids=[], live=new Map(), bank=new Map();
let fresh=40, ug140Count=0, ug140Fault=false, failure="";
const c_invalidObjectiveId=-1, libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0;
const IntToString=String, UMS_SaveInt=(k,v)=>bank.set(k,v), UMS_LoadInt=k=>bank.get(k)||0;
const libA55E0401_gf_GuiGet=k=>bank.get(k)||"", UMSX_BankKeyExists=(b,s,k)=>bank.has(k);
const DataTableSetString=(g,k,v)=>{failure=v};
const ObjectiveDestroyAll=g=>live.clear(), ObjectiveDestroy=id=>live.delete(id);
function UMSX_Objective(id,k,save){
    let name="AutoGoal"+k;
    if(save){
        bank.set("NameT"+name,true); bank.set("NameD"+name,true);
        bank.set(name,live.get(id)); return id;
    }
    id=++fresh; live.set(id,bank.get(name)); return id;
}
function UMSF50_CheckObjective(k,id){if(live.get(id)!==bank.get("AutoGoal"+k))throw Error(k);}
function make(id,title){live.set(id,title);return UMSG140_Publish(id);}
function check(ok){if(!ok)throw Error(failure||"bad sequence");}
let active=make(5,"old");
active=make(7,"new");
UMSG140_Save();
UMS_SaveInt("slot",UMSG140_Index(active));
check(UMSG140_Valid("slot") && UMSG140_Check());
const snapshot=()=>JSON.stringify([...bank].sort(([a],[b])=>a.localeCompare(b)));
const initial=snapshot();
UMSG140_Clear(1);
check(UMSG140_Index(active)===1);
make(7,"different");
bank.delete("NameTAutoGoalG140_1");
UMSG140_Load();
check(failure!=="" && live.size===1 && live.get(7)==="different");
failure="";
bank.set("NameTAutoGoalG140_1",true);
UMSG140_Load();
active=UMSG140_Resolve(UMS_LoadInt("slot"));
check(active===42 && [...live.values()].join()==="old,new");
UMSG140_Save();
UMS_SaveInt("slot",UMSG140_Index(active));
check(initial===snapshot() && failure==="");
UMS_SaveInt("slot",4);
check(!UMSG140_Valid("slot"));
UMSG140_Clear(1);
UMSG140_Save();
check(UMSG140_Check() && UMSG140_Resolve(1)===-1);
for(let i=1;i<=513;i++)UMSG140_Publish(i);
UMSG140_Save();
check(ug140Fault && !UMSG140_Check() && failure!=="");
"#,
    );
    let engine = Runtime::new().unwrap();
    let ctx = Context::full(&engine).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
