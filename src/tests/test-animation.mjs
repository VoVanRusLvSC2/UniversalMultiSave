import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const table=new Map(), bank=new Map(), calls=[];
let clock=0;
const api={
 IntToString:String, GameGetMissionTime:()=>clock, UnitIsAlive:Boolean, uxSkipped:0,
 UMSX_VisualKey:u=>'unit:'+u, FixedToInt:Math.trunc, c_animFlagPlayForever:2, c_animFlagForceLooping:8, libNtve_gf_MainActorofUnit:u=>u,
 DataTableValueExists:(_,k)=>table.has(k), DataTableValueRemove:(_,k)=>table.delete(k)
};
for(const [kind,zero] of Object.entries({Int:0,Fixed:0,Bool:false,String:''})){
 const saved=kind==='Fixed'?'Real':kind;
 api['DataTableGet'+kind]=(_,k)=>table.get(k)??zero;
 api['DataTableSet'+kind]=(_,k,v)=>table.set(k,v);
 api['UMS_Save'+saved]=(k,v)=>bank.set(k,v);
 api['UMS_Load'+saved]=k=>bank.get(k)??zero;
}
for(const verb of ['TurnAnimationPropertiesOn','TurnAnimationPropertiesOff','TurnAllAnimationPropertiesOff','TurnAnimationPropertiesOnWithBlendInOut','PlayAnimation','ClearAnimation','SetAnimationTime','SetAnimationDuration','SetAnimationTimeScale','SetAnimationCompletion']){
 api['libNtve_gf_'+verb]=(...args)=>calls.push([verb,...args]);
}
const program=fs.readFileSync('mod/Animation.galaxy','utf8')
 .replace(/^(?:string|fixed|void) (\w+)\(([^)]*)\)/gm,(_,fn,args)=>'function '+fn+'('+args.replace(/\w+ (\w+)/g,'$1')+')')
 .replace(/^    (?:int|string|fixed|bool|actor) /gm,'    let ');
vm.runInNewContext(program,api);
api.UMSX_PlayAnimation(2,'primary','Stand',0,0);
api.UMSX_PlayAnimation(2,'primary','Stand Work',13,0.25);
api.UMSX_PlayAnimation(2,'short','Attack',0,0);
api.UMSX_SetAnimationDuration(2,'short',1);
api.UMSX_PlayAnimation(2,'open','Open',0,0);
api.UMSX_SetAnimationDuration(2,'open',10);
api.UMSX_SetAnimationCompletion(2,'open',25);
clock=1;
api.UMSX_SetAnimationTime(2,'primary',2,true);
api.UMSX_SetAnimationTimeScale(2,'primary',0.5);
clock=3;
api.UMSX_AnimationIO(2,'saved',true);
assert.equal(bank.get('XAsaved_N'),2);
for(let rewind=0;rewind<20;rewind++){
 clock+=10;
 api.UMSX_PlayAnimation(5,'late','Death',0,0);
 calls.length=0;
 api.UMSX_AnimationIO(5,'saved',false);
 assert.ok(calls.some(([v,u,n])=>v==='ClearAnimation'&&u===5&&n==='late'));
 assert.deepEqual(calls.filter(([v])=>v==='PlayAnimation'),[
  ['PlayAnimation',5,'primary','Stand Work',13,0.25],['PlayAnimation',5,'open','Open',0,0]]);
 assert.deepEqual(calls.filter(([v])=>v==='SetAnimationTime'),[
  ['SetAnimationTime',5,'primary',3,true],['SetAnimationTime',5,'open',5.5,false]]);
 assert.equal(table.get('unit:5A'),2);
}
assert.equal(api.uxSkipped,0);
console.log('PASS unit animation flags, cursor, blend, expiry, replacement, recreation and 20 rewinds');

api.UMSX_TurnAllAnimationPropertiesOff(3);
api.UMSX_TurnAnimationPropertiesOn(3,'Cover');
api.UMSX_TurnAnimationPropertiesOnWithBlendInOut(3,'Flying','Jump','Land');
api.UMSX_TurnAnimationPropertiesOff(3,'Cover');
api.UMSX_PlayAnimation(3,'run','Walk',8,0);
api.UMSX_SetAnimationDuration(3,'run',2);
clock+=5;
api.UMSX_AnimationIO(3,'variant',true);
assert.equal(bank.get('XAvariant_0T'),1);
assert.equal(bank.get('XAvariant_PN'),2);
api.UMSX_TurnAnimationPropertiesOn(3,'Dead');
calls.length=0;
api.UMSX_AnimationIO(3,'variant',false);
assert.deepEqual(calls.slice(2,5),[
 ['TurnAllAnimationPropertiesOff',3],
 ['TurnAnimationPropertiesOnWithBlendInOut',3,'Flying','Jump','Land'],
 ['TurnAnimationPropertiesOff',3,'Cover']]);
console.log('PASS animation properties, blend pair, explicit Off, Clear All and looping offset');
