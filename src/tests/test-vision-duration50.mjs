// Execute the generated registry and countdown against fresh engine handles.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {visionRuntime} from "./vision-runtime.mjs";

const src=execFileSync("python",["-B","-c",[
    "from ums_scenario.analysis.vision_registry import observe_map",
    "from ums_scenario.templates import Lifecycle",
    "from ums_scenario.analysis.globals import ScriptState",
    "code='revealer[2][4] gv_view;\\nbool gt_Give_Func(bool a,bool b){VisRevealerCreate(1,RegionFromId(7));VisRevealArea(1,RegionEntireMap(),1.0,false);return true;}'",
    "print(observe_map({},'',code,ScriptState(),(7,),Lifecycle())[1])"
].join("\n")],{encoding:"utf8"}).replaceAll("\r","");
const {ctx,bag,placed,live}=visionRuntime(src);
let armed=false, registrations=0, busy=false;
Object.assign(ctx,{
    c_timeGame:0,umsr50Pulse:null,IntToFixed:Number,FixedToInt:Math.trunc,
    UMSX_Held:()=>false,UMS_IsLoading:()=>false,UMS_IsSaving:()=>busy,
    TriggerCreate:name=>name,
    TriggerAddEventTimePeriodic(trigger,interval,clock) {
        assert.deepEqual([trigger,interval,clock],["UMSR50_Pulse",0.0625,0]);
        registrations++;
    },
    TriggerEnable:(name,on)=>{assert.equal(name,"UMSR50_Pulse");armed=on;}
});
const pulse=()=>{if(armed)ctx.UMSR50_Pulse(false,true);};
const prior=ctx.UMSR47_VisRevealerCreate(1,placed);
ctx.gv_view[0][0]=prior;
ctx.UMSR50_Reveal(1,placed,0,false);
ctx.UMSR50_Reveal(1,ctx.UMSR47_RegionCircle({x:1,y:3},5),0.17,false);
ctx.UMSR50_Reveal(1,ctx.UMSR47_RegionEntireMap(),0.0625,false);
assert.equal(ctx.UMSR47_VisRevealerLastCreated(),prior);
busy=true;
pulse();
assert.equal(live.size,4);
busy=false;
pulse();
assert.equal(live.size,3);
ctx.UMSR47_SaveVision();
ctx.UMSR50_SaveDurations();
assert.equal(bag.get("IntSightTime50_0T"),2);
for(const [key,value] of [["SightTime50",0],["SightTime50_0",1],["SightTime50_0",4],
    ["SightTime50_0T",0],["SightTime50_0T",8388609],["SightTime50_0T","02"]]){
    const old=bag.get("Int"+key);
    bag.set("Int"+key,value);
    ctx["UMS.Block"]="";
    ctx.UMSR47_LoadVision();
    assert.match(ctx["UMS.Block"],/deadlines/);
    assert.equal(live.size,3);
    assert.equal(ctx.gv_view[0][0],prior);
    bag.set("Int"+key,old);
}
ctx["UMS.Block"]="";
for(let i=0;i<100;i++){
    pulse();pulse();
    assert.equal(live.size,2);
    assert.equal(armed,false);
    ctx.UMSR50_Reveal(3,placed,32767.0,false);
    ctx.UMSR50_Reveal(3,placed,0,false);
    assert.equal(live.size,4);
    ctx.UMSR47_LoadVision();
    assert.equal(ctx["UMS.Block"],"");
    assert.equal(live.size,3);
    assert.equal(ctx.UMSR47_VisRevealerLastCreated(),ctx.gv_view[0][0]);
    assert([...live].every(h=>h.player===2));
    pulse();
    assert.equal(live.size,3);
    pulse();
    assert.equal(live.size,2);
    assert.equal(ctx.UMSR47_VisRevealerLastCreated(),ctx.gv_view[0][0]);
}
assert.equal(registrations,1);
console.log("PASS timed and permanent reveals x100, player remap, private cursor, cancellation and damaged frames");
