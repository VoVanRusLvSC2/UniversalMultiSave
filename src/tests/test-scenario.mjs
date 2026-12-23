// Exercise Galaxy function bodies against a small deterministic bank and trigger host.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const table={}, bank={};
const word=(s,i)=>s.split(' ')[i-1];
const a={c_timeReal:1,Wait(){},ums_id:Boolean,ums_num:String,ums_fix:String,ums_bit:v=>v?'1':'0',
 ums_put:(k,v)=>bank[k]=v,ums_get:k=>bank[k]??'',ums_int:k=>Number(bank[k]??0),ums_hash:s=>[...s].reduce((h,c)=>(127*h+c.charCodeAt(0))%16000001,17),
 UMS_IsOpen:()=>true,StringLength:s=>s.length,StringSub:(s,i,j)=>s.slice(i-1,j),StringWord:word,
 ums_i:(s,i)=>Number(word(s,i)),ums_f:(s,i)=>Number(word(s,i)),
 DataTableValueRemove:(_,k)=>delete table[k],DataTableValueExists:(_,k)=>k in table,
 DataTableValueType:(_,k)=>typeof table[k]==='number'?1:4,DataTableSetInt:(_,k,v)=>table[k]=v,DataTableSetString:(_,k,v)=>table[k]=v,
 DataTableGetInt:(_,k)=>table[k],DataTableGetString:(_,k)=>table[k],
 c_dataTypeInt:1,c_dataTypeBool:2,c_dataTypeFixed:3,c_dataTypeString:4,
 TriggerExecute:t=>t(),TriggerGetFunction:t=>t.name,TriggerActiveCount:t=>t.active??0,TriggerEnable:(t,v)=>t.on=v,
 TriggerIsEnabled:t=>t.on,TriggerGetExecCount:t=>t.count,TriggerGetEvalCount:t=>t.count,ums_backup:false,ums_loading:false,
 ums_saving:false,ums_clock:String,FixedToInt:Math.floor,UMS_GetMissionTime:()=>9,ums_fail:assert.fail,ums_src:bank,ums_sec:'test',UMSX_BankKeyExists:(_,s,k)=>k in bank
};
for(const file of ['Values','Scenario','Scheduler','Director']){
 let s=fs.readFileSync('mod/'+file+'.galaxy','utf8');
 for(const [,type,size,key] of s.matchAll(/^(\w+)(?:\[(\d+)\])? (ums_\w+);/gm)){
 const init=type==='string'?'':type==='trigger'?null:0;
 a[key]=size?Array(+size).fill(init):init;
 }
 for(const [,name,args,body] of s.matchAll(/^\w+ (\w+)\(([^)]*)\) (\{[^\n]*\}|\{[\s\S]*?^\})/gm)){
 vm.runInNewContext('function '+name+'('+args.replace(/\w+ (\w+)/g,'$1')+') '+body.replace(/^    \b(int|fixed|bool|trigger|unitgroup|point|string|unit|playergroup|text|order|abilcmd|color|region|unitref|unitfilter|camerainfo|marker|soundlink) /gm,'    let ').replaceAll('(n/127773)','Math.trunc(n/127773)'),a);
 }
}
let hits=0,scene=0;
function reward(){hits++}
function step(){assert(a.UMS_GetCurrentInstance()>0);a.UMS_RunOnce('gift',reward)}
Object.assign(step,{count:3,on:true});
a.UMS_RegisterTrigger('callback',step);
a.UMS_RegisterScene('intro',()=>scene++);
a.UMS_StartScene('intro');
a.UMS_CreateSequence('wave');a.UMS_AddWait('wave',1);a.UMS_AddAction('wave',step);
a.UMS_StartSequence('wave');a.UMS_StartSequence('wave');
for(let i=0;i<8;i++){a.ums_advance(1);a.ums_advance(2)}
a.UMS_SetLocalInt(1,'id',42);a.UMS_SetLocalInt(2,'id',41);
a.UMS_SetMissionPhase('hold');a.UMS_SetRandomSeed(91);
a.ums_setNumber('E.busy',1);
const io=save=>{for(const fn of ['ums_fieldsIO','ums_logIO','ums_sequenceIO','ums_triggerIO','ums_directIO'])a[fn](save)};
io(true);
const roll=a.UMS_RandomStreamInt('raid',1,999);
for(let pass=1;pass<=20;pass++){
 a.UMS_SetInt('future',5);step.on=false;step.active=1;step.count++;a.UMS_CompleteScene('intro');
 io(false);a.ums_releaseDirectors();
 assert.equal(scene,pass+1);assert.equal(step.on,true);assert(a.ums_conflicts>0);
 assert.equal(a.UMS_GetMissionPhase(),'hold');assert.equal(a.UMS_GetInt('future'),0);assert.equal(a.UMS_GetEventState('busy'),3);
 assert.equal(a.UMS_GetLocalInt(1,'id'),42);assert.equal(a.UMS_GetLocalInt(2,'id'),41);
 assert.equal(a.UMS_RandomStreamInt('raid',1,999),roll);
 assert.equal(a.UMS_GetSequenceRemaining('wave'),.5);
 for(let i=0;i<9;i++){a.ums_advance(1);a.ums_advance(2)}
 assert.equal(hits,pass);assert.equal(a.UMS_IsSequenceRunning('wave'),false);
}
a.UMS_CompleteScene('intro');io(true);io(false);a.ums_releaseDirectors();assert.equal(scene,21);
console.log('PASS 20 restores, two instances, local values, reward claims, trigger conflict, scene, seeded stream');

// Observe key comparisons on sequential capture, shuffled replay and rebind.
const triggers=Array.from({length:1023},(_,i)=>({count:i,on:true}));
triggers.forEach((t,i)=>a.UMS_RegisterTrigger("test"+i,t));
assert.equal(a.ums_trackCount,1024);
let reads=0;
a.ums_trackKeys=new Proxy(a.ums_trackKeys,{get:(v,k)=>{reads++;return v[k];}});
for(let round=0;round<4;round++){
 a.UMS_RegisterTrigger("callback",step);
 triggers.forEach((t,i)=>a.UMS_RegisterTrigger("test"+i,t));
}
assert.equal(reads,4096);
for(const i of [244,0,749,3,1022]) {
 const t={on:false,count:33};
 a.UMS_RegisterTrigger("test"+i,t);
 assert.equal(a.UMS_GetTrigger("test"+i),t);
}
assert.equal(a.ums_trackCount,1024);
assert.equal(a.UMS_GetTrigger("callback"),step);
console.log("PASS 1024 stable trigger registrations use 1024 comparisons per pass and shuffled rebinding preserves identities");

// Start a fresh registry, including registration after a menu acquired the hold.
a.ums_trackCount=0;
a.ums_trackCursor=0;
a.ums_holdActive=true;
const tick={name:"tick",count:0,on:true}, normal={name:"normal",count:0,on:true};
a.UMS_RegisterTick("tick",tick);
a.UMS_RegisterTrigger("normal",normal);
assert.equal(tick.on,false);
for(let cut=0;cut<100;cut++){
 const expected=cut%2===0;
 a.ums_freezeTicks(true);
 a.UMS_RegisterTick("tick",tick);
 a.ums_backup=false;
 a.ums_triggerIO(true);
 const saved={...bank};
 a.ums_freezeTicks(false);
 assert.equal(tick.on,expected);
 tick.on=!expected;
 a.ums_freezeTicks(true);
 a.ums_backup=true;
 a.ums_triggerIO(true);
 const emergency={...bank};
 assert.equal(a.ums_savedOn[0],expected);
 for(const [snapshot,logical] of [[saved,expected],[emergency,!expected],[saved,expected]]) {
   Object.assign(bank,snapshot);
   a.ums_triggerIO(false);
   assert.equal(a.ums_triggerIssue,"");
   assert.deepEqual([tick.on,normal.on,a.ums_tickOn[0]],[false,true,logical]);
 }
 a.ums_freezeTicks(false);
 assert.equal(tick.on,expected);
 tick.on=!expected;
}
console.log("PASS private tick suspension, normal and emergency enablement, repeated holds x100");
