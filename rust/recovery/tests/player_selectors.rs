//! Exercise the real Galaxy journal with deterministic registration and bank doubles.
#[path = "support/galaxy_functions.rs"]
mod galaxy_functions;
use rquickjs::{CatchResultExt, Context, Runtime};

#[test]
fn startup_seats_are_sampled_once_and_verified_without_registration_replay() {
    let mut script = String::new();
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/UniversalMultiSave.SC2Mod/Base.SC2Data/LibA55E0401.galaxy"),
        &[
            "UMSX_RecordPlayerEvent",
            "UMSX_TriggerAddEventPlayerPropChange",
            "UMSX_PlayerEventSnapshot",
        ],
    );
    galaxy_functions::append(
        &mut script,
        include_str!("../../../src/ums_scenario/galaxy/PlayerSelectors.galaxy"),
        &[
            "UMSX_TriggerAddEventPlayerEffectUsed",
            "UMSX_TriggerAddEventKeyPressed",
        ],
    );
    script.push_str(
        r#"
const table=new Map(), bank=new Map(), registrations=[];
const DataTableValueExists=(g,k)=>table.has(k);
const DataTableSetInt=(g,k,v)=>table.set(k,v), DataTableSetTrigger=DataTableSetInt;
const DataTableGetInt=(g,k)=>table.get(k), DataTableGetTrigger=DataTableGetInt;
const UMS_SaveString=(k,v)=>bank.set(k,v), UMS_LoadString=k=>bank.get(k)??"";
const IntToString=String, StringToInt=Number, TriggerGetFunction=h=>h.callback;
const c_maxPlayers=16, libA55E0401_gv_ums_route=[0,1,2,3];
const TriggerAddEventKeyPressed=(...args)=>registrations.push(args);
const TriggerAddEventPlayerEffectUsed=(...args)=>registrations.push(args);
const TriggerAddEventPlayerPropChange=(...args)=>registrations.push(args);
function check(ok,msg){if(!ok)throw Error(msg);}
let reads=0;
function startup(player) {
    const handler={callback:"OnAction"};
    const EventPlayer=()=>{reads++;return player;};
    UMSX_TriggerAddEventKeyPressed(handler,EventPlayer(),13,true,2,1,0);
    UMSX_TriggerAddEventPlayerEffectUsed(handler,0,"Heal");
    UMSX_TriggerAddEventPlayerPropChange(handler,-1,7);
    return handler;
}
const snapshot=(h,save=false)=>UMSX_PlayerEventSnapshot("test",h,"OnAction",3,save);
const first=startup(2);
check(registrations[0][0]===first && registrations[0].slice(1).join()==="2,13,true,2,1,0","key filters");
check(registrations[1][0]===first && registrations[1].slice(1).join()==="0,Heal","effect filters");
check(snapshot(first,true) && snapshot(first),"same owner");
check([...bank.values()].join()==="2,0,-1","saved seats");
const next=startup(3);
check(!snapshot(first) && !snapshot(next),"stale owner or wrong route");
libA55E0401_gv_ums_route[2]=3;
check(snapshot(next),"routed seat");
check(!snapshot(null) && !snapshot({callback:"OnAction"}),"missing or duplicate owner");
check(!UMSX_PlayerEventSnapshot("test",next,"Other",3,false),"callback");
check(!UMSX_PlayerEventSnapshot("test",next,"OnAction",2,false),"count");
for(const bad of ["","02","2x","0","-1"]){
    bank.set("testListen0",bad);
    check(!snapshot(next),"invalid or mismatched saved seat");
}
bank.set("testListen0","2");
bank.delete("testListen1");
check(!snapshot(next),"missing saved wildcard");
bank.set("testListen1","0");
check(snapshot(next),"repaired bank");
table.delete("UMS.playerEvent.OnAction.2");
check(!snapshot(next),"missing live seat");
check(reads===2 && registrations.length===6,"replayed during verification");
"#,
    );
    let engine = Runtime::new().unwrap();
    let ctx = Context::full(&engine).unwrap();
    ctx.with(|ctx| ctx.eval::<(), _>(script).catch(&ctx).unwrap());
}
