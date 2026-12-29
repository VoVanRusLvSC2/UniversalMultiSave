import {trackedSource} from "./tracked-source.mjs";
// Exercise the generated campaign adapter with actual wave membership changes.
import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const adapter = String.raw`
from ums_scenario.events import ai_workers
from ums_scenario.templates import galaxy
workers, waves, count = ai_workers("// test\nAISetAPM(2,70);", galaxy("AIWaves"))
hooks, marker, body = workers.partition("// test")
assert marker and count == 1 and "UMSA_Rate(2,70)" in body
print(hooks + waves)
`;
const source=execFileSync('python',['-B','-c',adapter],{encoding:'utf8'});
const flags=fs.readFileSync('mod/World.galaxy','utf8').match(/int ums_waveBits[\s\S]*?void ums_waveFlags[\s\S]*?^}/m)[0];
const code=(source+flags).replace(/^(int|bool)\[16\] (\w+);/gm,'var $2=Array(16).fill(0);')
    .replace(/^(int|void|bool) (\w+)\(([^)]*)\) \{/gm,(_,t,n,args)=>
      'function '+n+'('+args.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|fixed|string|point|bool|unit|unitgroup|wave) /gm,'$1var ');
const a={},b={},extra={},w={state:1,goal:20,members:[a,b]};
a.wave=w;b.wave=w;
let starts=0,mode=1,rate=0,orders=0,active=true,home=1,report='';
const bank={};
const api={
 c_maxPlayers:3,c_playerTypeComputer:2,c_playerStatusActive:1,c_waveStateAttack:1,c_waveStateDefend:2,
 c_townStateEstablished:1,c_townMax:10,c_unitCountAll:0,PlayerType:p=>p,PlayerStatus:()=>1,
 UMS_GetRestoreMode:()=>mode,AIIsCampaign:()=>active,AICampaignStart:()=>{active=true;starts++},
 AISetAPM:(p,v)=>rate=v,AIGetMainTown:()=>home,AISetMainTown:(p,v)=>home=v,
 AIGetTownState:()=>1,AIGetTownLocation:(p,t)=>t*10,UnitGroup:()=>[a,b],UnitGroupEmpty:()=>[],
 RegionEntireMap(){},UnitFilter(){},UnitGroupCount:g=>g.length,UnitGroupUnit:(g,n)=>g[n-1],
 UnitIsAlive:u=>!u.dead, UnitGetOwner:()=>2,UnitGroupHasUnit:(g,u)=>g.includes(u),
 UnitGroupAddUnitGroup:(g,h)=>g.push(...h),AIUnitGetWave:u=>u.wave,
 AIWaveGetUnits:w=>w.members,AIWaveGoal:w=>w.goal,AIWaveState:w=>w.state,
 AIWaveAddUnit:(w,u)=>{u.wave=w;w.members.push(u)}, AIWaveTargetPoint:x=>x,
 AIWaveSetType:(w,state,goal)=>{orders++;w.state=state;w.goal=goal},
 DistanceBetweenPoints:(x,y)=>Math.abs(x-y),IntToString:String,DataTableSetString:(t,k,s)=>report=s,
 StringWord:s=>s,ums_i:Number,AIIsNotUsableInWaves:u=>!!u.excluded,AIIsIgnoredByWave:u=>!!u.ignore,
 AISetIgnoredByWave:(u,v)=>u.ignore=v,AISetUnitNotUsableInWaves:(u,v)=>u.excluded=v};
for(const t of ['Int','Bool','Group','Point']){
    api['UMS_Save'+t]=(k,v)=>bank[k]=Array.isArray(v)?[...v]:v;
    api['UMS_Load'+t]=k=>bank[k];
}
vm.runInNewContext(code,api);
for(const bits of [3,0,1,2,0]){
    api.ums_waveFlags(a,String(bits),20);
    assert.equal(api.ums_waveBits(a),bits);
}
api.UMSA_Rate(2,70);
api.UMSA_Waves(true);
assert.equal(bank.AI21_2_n,1);
b.wave=null;w.members=[a];home=2;active=false;rate=10;mode=0;
api.UMSA_Waves(false);
assert.equal(starts,0);
active=true;w.goal=85;
api.UMSA_Waves(false);
assert.equal(b.wave,null);
assert.equal(w.goal,85);
active=false;mode=1;
for(let i=0;i<20;i++)api.UMSA_Waves(false);
assert.equal(home,1);
assert.equal(rate,70);
assert.equal(starts,1);
assert.equal(orders,1);
assert.equal(w.goal,20);
assert.equal(b.wave,w);
assert.deepEqual(w.members,[a,b]);
assert.match(report,/Wave goals\s+1 \/ 1/);
w.members.push(extra);w.goal=60;
api.UMSA_Waves(false);
assert.equal(w.goal,60);
assert.match(report,/Wave goals\s+0 \/ 1/);
w.members=[a,b];b.wave={};
api.UMSA_Waves(false);
assert.equal(orders,1);
b.wave=null;a.wave=null;
api.UMSA_Waves(false);
assert.equal(orders,1);
console.log('PASS wave flags, Safe mode, startup, rate, town, rejoin and goal across 20 restores, foreign or split waves skipped');

// Test the actual partial-period handoff and a map overriding the next interval.
const registry=fs.readFileSync('mod/Registry.galaxy','utf8');
const tracked=trackedSource;
const timerCode=['ums_expire','ums_timeIO','UMSX_RestoreInterval'].map(n=>(n.startsWith('UMSX_')?tracked:registry).match(
    new RegExp('^(?:bool|void) '+n+'\\([\\s\\S]*?^}','m'))[0]).join('\n')
    .replace(/^(?:bool|void) (\w+)\(([^)]*)\) \{/gm,(_,n,p)=>
        'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
    .replace(/^(\s*)(int|string|timer|bool) /gm,'$1var ');
const t={},saved={},read=(s,n)=>Number(s.split(' ')[n-1]);
let override;
const clock={UMSX_Dormant:()=>false,UMSX_Expired:()=>false,UMSX_ParkExpired:()=>false,ums_rearmVersion:[0],ums_expiry:[{}],TriggerEnable:(hook,on)=>hook.on=on,uxCount:1,uxRestoredSlice:[0],UMSX_TimerIndex:timer=>timer===t?0:1,
    ums_timers:[t],ums_reg:1,ums_epoch:1,ums_kind:['timer'],ums_privateClock:[],ums_armed:[false],
    ums_periodic:[true],ums_clockType:[0],ums_period:[180],ums_timerCount:0,ums_timerOK:0,
    ums_fix:String,ums_num:String,ums_bit:Number,ums_i:read,ums_f:read,
    ums_put:(k,v)=>saved[k]=v,ums_get:k=>saved[k],EventTimer:()=>t,c_timeReal:1,
    Wait:()=>override?.(),TimerPause:(t,paused)=>t.paused=paused,TimerIsPaused:t=>t.paused,
    TimerGetDuration:t=>t.duration,TimerGetRemaining:t=>t.left,
    TimerStart:(t,duration,repeat)=>Object.assign(t,{duration,left:duration,repeat,paused:false})};
clock.UMSX_TimerPaused=clock.TimerIsPaused;clock.UMSX_SetTimerPause=clock.TimerPause;
vm.runInNewContext(timerCode,clock);
for(const remaining of [7,17,40]) for(const period of [180,300,220,180,300,180]){
    clock.ums_period[0]=period;
    clock.TimerStart(t,period,true);t.left=remaining;
    clock.ums_timeIO(0,'Wave',true);
    for(let i=0;i<5;i++){
        clock.ums_timeIO(0,'Wave',false);
        assert.equal(clock.ums_expiry[0].on,true);
        assert.equal(t.left,remaining);
        assert.equal(clock.uxRestoredSlice[0],remaining);
        assert(!t.repeat);
        t.left=0;
        clock.ums_expire(false,true);
        assert.equal(clock.ums_expiry[0].on,false);
        assert(t.repeat);
        assert.equal(t.left,period);
    }
    clock.ums_timeIO(0,'Wave',false);
    t.left=0;
    override=()=>clock.TimerStart(t,43,false);
    clock.ums_expire(false,true);
    override=null;
    assert.equal(t.left,43);
    clock.ums_privateClock[0]=true;
    clock.ums_timeIO(0,'Wave',false);
    t.left=0;
    override=()=>assert.fail("private clock rearm cannot yield");
    clock.ums_expire(false,true);
    assert.equal(t.left,period);
    clock.ums_privateClock[0]=false;
    override=null;
    t.left=0;t.paused=true;
    clock.ums_timeIO(0,'Wave',true);
    clock.ums_timeIO(0,'Wave',false);
    assert(t.repeat && t.paused && t.left===period);
}
console.log('PASS 7s, 17s and 40s on six attack periods, five partial reloads each, exact expiry and map-owned timer restart');

clock.ums_privateClock[0]=true;
clock.ums_periodic[0]=false;
clock.ums_period[0]=200;
clock.TimerStart(t,200,false);
t.left=7;
clock.ums_timeIO(0,"before",true);
t.left=0;
clock.ums_timeIO(0,"after",true);
for (let i=0;i<100;i++){
    clock.TimerStart(t,200,false);
    clock.ums_timeIO(0,"after",false);
    assert(t.paused && t.left===200);
    clock.ums_timeIO(0,"again",true);
    assert.equal(read(saved.again,1),0);
    clock.ums_timeIO(0,"again",false);
    assert(t.paused);
    clock.ums_timeIO(0,"before",false);
    assert(!t.paused && !t.repeat && t.left===7);
    t.left=0;
    clock.ums_expire(false,true);
    assert.equal(t.left,0);
}
console.log("PASS private deadline before and after firing across 100 loads and immediate resaves");

const oneShot=fs.readFileSync("ums_scenario/galaxy/ElapsedEvents.galaxy","utf8")
    .replace(/^void UMSA_RunOnce.*$/m,"function UMSA_RunOnce(handler,key,deadline,clock,domain) {")
    .replace(/^void UMSA_Once.*$/m,"function UMSA_Once(handler,key,deadline,domain) {")
    .replace(/^    (timer|int) /gm,"    let ");
const timers=[],bindings=[],legacy=[],reports=[];
const installer={
  libA55E0401_gv_ums_reg:0,libA55E0401_gv_ums_timers:timers,libA55E0401_gv_ums_privateClock:[],
  c_timeGame:0,TimerCreate:()=>({}),TimerStart:clock.TimerStart,
  TriggerAddEventTimer:(h,t)=>bindings.push([h,t]),
  UMS_RegisterTimerEx(k,t,loop,period,kind){
    assert.equal(loop,false);
    assert.equal(period,t.duration);
    assert.equal(kind,0);
    timers.push(t);
    installer.libA55E0401_gv_ums_reg++;
  },
  TriggerAddEventTimeElapsed:(h,d,c)=>legacy.push([h,d,c]),
  DataTableSetString:(g,k,v)=>reports.push(v),
};
vm.runInNewContext(oneShot,installer);
for(let i=0;i<100;i++){
    installer.UMSA_Once(i,"deadline"+i,200+i,0);
    assert.equal(bindings[i][1],timers[i]);
    assert(!timers[i].repeat && timers[i].left===200+i);
    assert(installer.libA55E0401_gv_ums_privateClock[i]);
}
installer.libA55E0401_gv_ums_reg=2048;
installer.UMSA_Once(101,"full",1,0);
assert.deepEqual(legacy,[[101,1,0]]);
assert.equal(bindings.length,100);
assert.equal(reports.length,1);
console.log("PASS private deadline installs distinct timers, full registry retains original event with diagnostic");

installer.libA55E0401_gv_ums_reg=100;
const existing={};
installer.UMSA_RunOnce(102,"computed",14.75,existing,0);
assert.equal(timers[100],existing);
assert.equal(existing.left,14.75);
assert.equal(bindings.length,100);
assert.equal(legacy.length,1);
console.log("PASS computed deadline uses the existing timer without a second event binding");

// Execute both the emitted installation and the registry paths. The original
// clock type must survive the shortened first interval and every rearm.
const periodic=fs.readFileSync("ums_scenario/galaxy/PeriodicEvents.galaxy","utf8")
    .split("void UMSA_InstallClocks")[0]
    .replace(/^void UMSA_RunClock.*$/m,"function UMSA_RunClock(handler,key,period,clock,domain) {")
    .replace(/^void UMSA_Clock.*$/m,"function UMSA_Clock(handler,key,period,domain) {")
    .replace(/^    int /gm,"    let ");
const clockStarts=[];
clock.TimerStart=(timer,d,loop,kind)=>{
    clockStarts.push([d,loop,kind]);
    Object.assign(timer,{duration:d,left:d,repeat:loop,paused:false});
};
Object.assign(installer,{
    TimerStart:clock.TimerStart,TimerCreate:()=>t,
    libA55E0401_gv_ums_reg:0,
    libA55E0401_gv_ums_timers:clock.ums_timers,
    libA55E0401_gv_ums_privateClock:clock.ums_privateClock,
    UMS_RegisterTimerEx(key,timer,loop,period,kind){
        assert.equal(timer,t);
        installer.libA55E0401_gv_ums_reg=1;
        clock.ums_clockType[0]=kind;
        clock.ums_periodic[0]=loop;
        clock.ums_period[0]=period;
    },
    TriggerAddEventTimePeriodic:(h,d,c)=>legacy.push([h,d,c]),
});
vm.runInNewContext(periodic,installer);
for(const loop of [true,false]){
    installer.libA55E0401_gv_ums_reg=0;
    installer[loop?"UMSA_Clock":"UMSA_Once"](4,"real",10,1);
    assert.deepEqual(clockStarts.at(-1),[10,loop,1]);
    assert.equal(clock.ums_clockType[0],1);
    t.left=2.5;
    clock.ums_timeIO(0,"real",true);
    for(let i=0;i<100;i++){
        clock.ums_timeIO(0,"real",false);
        assert.deepEqual(clockStarts.at(-1),[2.5,false,1]);
        t.left=0;
        clock.ums_expire(false,true);
        assert.deepEqual(clockStarts.at(-1),loop?[10,true,1]:[2.5,false,1]);
    }
}
installer.libA55E0401_gv_ums_reg=2048;
installer.UMSA_Clock(3,"real",7,1);
assert.deepEqual(legacy.at(-1),[3,7,1]);
console.log("PASS real-time deadlines and periodic clocks retain the original domain through x100 reloads and fallback");
