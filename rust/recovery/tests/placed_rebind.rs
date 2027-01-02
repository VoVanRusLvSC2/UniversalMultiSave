//! Execute the emitted rebind function with independent placement lifetimes.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};
use ums_galaxy::events::rewind;

#[test]
fn placed_filters_follow_both_units_once_per_replacement() {
    let rows = vec![
        (
            "UnitRegion".into(),
            "gt_A".into(),
            "10".into(),
            ", RegionFromId(7), false".into(),
            false,
        ),
        (
            "UnitRange".into(),
            "gt_B".into(),
            "10".into(),
            ", UnitFromId(20), 1.25, true".into(),
            false,
        ),
    ];
    let facts = (vec![], vec![], vec!["10".into(), "20".into()], rows.clone());
    let patch = rewind::plan(
        "",
        vec!["gt_A".into(), "gt_B".into()],
        facts,
        &rows,
        &Default::default(),
    )
    .unwrap();
    let mut script = String::new();
    galaxy_functions::append(&mut script, &patch.code, &["UMSR_Rebind"]);
    script.push_str(
        r#"
let gt_A=1, gt_B=2, first=100, second=200, regions=0, ranges=0;
let umsrLast0, umsrLast1, umsrLast1Center;
function UnitFromId(id){return id===10?first:id===20?second:null;}
const UMS_Placed=UnitFromId, UnitRefFromUnit=x=>x, RegionFromId=x=>x;
function check(ok){if(!ok) throw Error("incorrect registration");}
function TriggerAddEventUnitRegion(t,u,r,enter){
    check(t===1 && u===first && u!=null && r===7 && enter===false);
    ++regions;
}
function TriggerAddEventUnitRange(t,u,c,d,enter){
    check(t===2 && u===first && c===second && u!=null && c!=null && d===1.25 && enter===true);
    ++ranges;
}
"#,
    );
    for line in patch.install.iter().filter(|s| s.contains("UnitFromId(")) {
        script.push_str(line);
    }
    script.push_str(
        r#"
UMSR_Rebind();
check(regions===0 && ranges===0);
for(let i=1;i<=100;i++){
    first=null;
    UMSR_Rebind();
    first=1000+i;
    UMSR_Rebind();
    UMSR_Rebind();
    check(regions===i && ranges===2*i-1);
    second=null;
    UMSR_Rebind();
    second=2000+i;
    UMSR_Rebind();
    UMSR_Rebind();
    check(regions===i && ranges===2*i);
}
gt_B=null;
second=3000;
UMSR_Rebind();
check(ranges===200);
"#,
    );
    let runtime = Runtime::new().unwrap();
    let context = Context::full(&runtime).unwrap();
    context.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}

#[test]
fn one_shot_checkpoint_before_and_after_retirement() {
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/mod/Scenario.galaxy"),
        &["ums_triggerIO"],
    );
    script.push_str(r#"
let bank={}, ums_src, ums_sec, ums_triggerMatches, ums_triggerSeen, ums_triggerIssue;
let ums_trackCount=1, ums_trackKeys=["key"], ums_factory=[""], ums_backup=false;
let ums_savedOn=[], ums_savedRun=[], ums_savedActive=[], ums_seenRun=[], ums_lastRun=[0];
let ums_tickHeld=[false], ums_baseEval=[0], ums_baseRun=[0], ums_tracked=[];
function check(x){if(!x) throw Error("trigger state mismatch: "+ums_triggerIssue);}
function ums_put(k,v){bank[k]=v;}
const ums_get=k=>bank[k], ums_int=k=>Number(bank[k]), ums_bit=b=>b?"1":"0", ums_num=String;
const UMSX_BankKeyExists=(a,b,k)=>k in bank, StringWord=(s,n)=>s.split(" ")[n-1];
const ums_i=(s,n)=>Number(StringWord(s,n)), TriggerGetExecCount=t=>t.runs;
const TriggerGetEvalCount=t=>t.tests, TriggerGetFunction=t=>"OnRange", TriggerActiveCount=t=>0;
const TriggerEnable=(t,b)=>{t.on=b;}, TriggerIsEnabled=t=>t.on;
function restart(){ums_tracked=[{on:true,runs:0,tests:0}]; ums_baseEval=[0]; ums_baseRun=[0];}
function hit(ok){
    const t=ums_tracked[0]; if(!t.on)return 0;
    t.tests++; if(!ok)return 0;
    t.runs++; TriggerEnable(t,false); return 1;
}
function restore(snapshot,enabled,count){
    bank=snapshot;
    ums_triggerIO(false);
    check(ums_triggerIssue==="" && ums_triggerMatches===1 && ums_tracked[0].on===enabled);
    check(ums_tracked[0].runs+ums_baseRun[0]===count && ums_tracked[0].tests+ums_baseEval[0]===count+1);
}
restart();
check(hit(false)===0);
ums_triggerIO(true); const before={...bank};
check(hit(true)===1 && hit(true)===0);
ums_triggerIO(true); const after={...bank};
for(let i=0;i<100;i++){
    if(i%2===0)restart();
    restore(after,false,1); check(hit(true)===0);
    restore(before,true,0); check(hit(true)===1 && hit(true)===0);
    restore(before,true,0); check(hit(true)===1);
    restore(after,false,1); check(hit(true)===0);
}
"#);
    let rt = Runtime::new().unwrap();
    let ctx = Context::full(&rt).unwrap();
    ctx.with(|c| c.eval::<(), _>(script).catch(&c).unwrap());
}

#[test]
fn guarded_group_operand_is_sampled_once_and_rejected_when_live() {
    let source = include_str!("../../../src/ums_scenario/galaxy/GroupInput.galaxy")
        .replace("@id", "1")
        .replace("@params", ",string abilityFilter,string unitFilter")
        .replace(
            "@call",
            "TriggerAddEventUnitCreated(handler,selector,abilityFilter,unitFilter)",
        );
    let mut script = String::new();
    galaxy_functions::append(&mut script, &source, &["UMSE50_Unit1", "UMSE50_Listen1"]);
    script.push_str(r#"
let umse50Count1,umse50Samples1,umse50Owner1,umse50Empty1,field=7,k="field",bank,issue,reads;
function UnitGroupUnit(group,index){reads++;return group[index];}
function TriggerAddEventUnitCreated(t,u,a,b){if(t!==field || a!=="Train" || b!==null)throw Error("operands");}
function UMS_SaveInt(key,v){bank=v;}
function UMS_LoadInt(key){return bank;}
function DataTableSetString(global,key,msg){issue=msg;}
function save(){
"#);
    script.push_str(include_str!(
        "../../../src/ums_scenario/galaxy/UnitInputSave50.galaxy"
    ));
    script.push_str("\n}\nfunction verify(){\n");
    script.push_str(include_str!(
        "../../../src/ums_scenario/galaxy/UnitInputCheck50.galaxy"
    ));
    script.push_str(
        r#"
return true;}
function init(unit){
    issue="";reads=umse50Count1=umse50Samples1=0;
    UMSE50_Listen1(field,UMSE50_Unit1([unit],0),"Train",null);
}
function check(ok){if(!ok)throw Error("group sample mismatch");}
init(null); save();check(!issue && bank===1 && reads===1);
for(let i=0;i<100;i++){check(verify() && reads===1);}
init(11); check(!verify() && issue); issue="";bank=0;save();check(issue && bank===0);
init(null);check(!verify());bank=1;init(null);umse50Owner1=8;check(!verify());
init(null);umse50Count1++;check(!verify());
init(null);umse50Samples1++;check(!verify());
"#,
    );
    let rt = Runtime::new().unwrap();
    let ctx = Context::full(&rt).unwrap();
    let script = script.replace("@id", "1").replace("@field", "field");
    ctx.with(|c| c.eval::<(), _>(script).catch(&c).unwrap());
}
