import {trackedSource} from "./tracked-source.mjs";
// Exercise the Galaxy codecs with deterministic substitutes for native SC2 objects.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
const store=new Map(), units=[null,{id:1},{id:2}];
const word=(s,i)=>Number(s.split(' ')[i-1]);
const api={
  ums_saving:true,ums_writeFailed:false,ums_badReferences:0,ums_src:store,ums_sec:'work',
  ums_put:(k,v)=>store.set(k,v),ums_get:k=>store.get(k)??'',ums_int:k=>Number(store.get(k)??0),
  ums_num:String,ums_number:Number,ums_real:Number,ums_fix:String,ums_bit:v=>v?'1':'0',ums_i:word,ums_f:word,
  ums_pos:p=>p.slice(0,2).join(' '),ums_pt:s=>s.split(' ').slice(0,2).map(Number),
  PointGetHeight:p=>p[2],PointGetFacing:p=>p[3],PointSetHeight:(p,h)=>p[2]=h,PointSetFacing:(p,a)=>p[3]=a,
  ums_uid:u=>u?.id??0,ums_ref:i=>units[i]??null,ums_dest:[0,2,1],c_maxPlayers:3,
  UnitIsValid:u=>!!u&&!u.removed,UnitIsAlive:u=>!u.dead,ums_loading:true,DataTableSetString:(_,k,v)=>api[k]=v,
  c_unitCountAll:0,UnitGroupCount:g=>g.length,UnitGroupUnit:(g,i)=>g[i-1],UnitGroupEmpty:()=>[],UnitGroupAdd:(g,u)=>{if(!g.includes(u))g.push(u);},
  UMSX_BankKeyExists:(b,s,k)=>b.has(k),UMSX_BankValueSetFromText:(b,s,k,v)=>b.set(k,v),UMSX_BankValueGetAsText:(b,s,k)=>b.get(k),
  StringToText:String,StringLength:s=>s.length,StringSub:(s,i,j)=>s.slice(i-1,j),
  ColorGetComponent:(c,i)=>c[i],ColorWithAlpha:(...v)=>v,
  AbilityCommandGetAbility:v=>v[0],AbilityCommandGetCommand:v=>v[1],AbilityCommand:(...v)=>v,
  SoundLinkId:v=>v[0],SoundLinkAsset:v=>v[1],SoundLink:(...v)=>v,
  OrderGetTargetType:o=>o.type,OrderGetPlayer:o=>o.player,OrderGetAbilityCommand:o=>o.cmd,OrderGetTargetUnit:o=>o.target,
  UMSX_TargetKind:(a,i,k)=>k,c_orderTargetNone:0,c_orderTargetPoint:1,c_orderTargetUnit:2,c_orderTargetItem:3,
  OrderTargetingUnit:(cmd,target)=>({cmd,target,type:2}),OrderSetPlayer:(o,p)=>o.player=p,
  UnitFilter:()=>[],UnitFilterGetState:(f,i)=>f[i],UnitFilterSetState:(f,i,x)=>f[i]=x,
  CameraInfoDefault:()=>({values:[]}),CameraInfoGetValue:(c,i)=>c.values[i],CameraInfoGetTarget:c=>c.target,
  CameraInfoSetValue:(c,i,x)=>c.values[i]=x,CameraInfoSetTarget:(c,p)=>c.target=p
};
const flags=['Alternate','Repeat','TargetSelf','Continuous','BuildOnSelf','AttackOnce','Queued','User'];
flags.forEach((name,i)=>api['c_cmd'+name]=1<<i);
api.OrderGetFlag=(o,mask)=>!!(o.flags & mask);
api.OrderSetFlag=(o,mask,v)=>{o.flags=v?(o.flags|mask):(o.flags&~mask)};
for(const file of ['Core','Values','Tracked']){
 const src=file==='Tracked' ? trackedSource : fs.readFileSync('mod/'+file+'.galaxy','utf8');
 for(const [,name,args,body] of src.matchAll(/^\w+ (UMS_(?:Save|Load)\w+|ums_unitToken|ums_decodeUnit|UMSX_OrderFlags|UMSX_OrderApply)\(([^)]*)\) (\{[^\n]*\}|\{[^]*?^ ?\})/gm)){
  vm.runInNewContext('function '+name+'('+args.replace(/\w+ (\w+)/g,'$1')+') '+body.replace(/^    (?:int|bool|string|unit|unitgroup|point|order|abilcmd|unitfilter|camerainfo) (\w+)(?=;| *=)/gm,'    let $1'),api);
 }
}
const values={Int:-71,Byte:255,Bool:false,Real:1.625,String:'',Text:'Текст <n/> 測試',Point:[1.5,4,0.25,270],
 Unit:units[1],Group:units.slice(1),Color:[0,1,.5,.75],Command:['Move',4],SoundLink:['Alert',7],
 CameraInfo:{values:Array.from({length:15},(_,i)=>i/2),target:[5,9,0,180]},Filter:Array.from({length:62},(_,i)=>i%3)};
for(const [kind,v] of Object.entries(values)){
 api['UMS_Save'+kind](kind,v);
 for(let i=0;i<20;i++)assert.deepEqual(api['UMS_Load'+kind](kind),v,kind);
}
api.UMS_SaveGroup("untracked",[units[1],{id:0}]);
assert.equal(api.ums_writeFailed,true,"untracked member encoded as a valid empty slot");
api.ums_writeFailed=false;
for(let flags=0;flags<256;flags++){
 api.UMS_SaveOrder('order',{type:2,cmd:values.Command,player:1,target:units[1],flags});
 assert.equal(api.UMS_LoadOrder('order').flags??0,flags&63);
}
console.log("PASS stored orders retain semantic modifiers for all 256 masks, no synthetic user dispatch");
units[1]={id:1,rebuilt:true};
assert.equal(api.UMS_LoadOrder('order').target,units[1]);
assert.equal(api.UMS_LoadOrder('order').player,2);
units[1]=null;
assert.equal(api.UMS_LoadOrder('order'),null);
assert.equal(api.ums_badReferences,1);
api.UMS_SavePoint('absent',null);
assert.equal(api.UMS_LoadPoint('absent'),null);
console.log('PASS typed values x20, RGBA, camera, filter, order remapping and unresolved references');


// Live handles keep their own identity. The checkpoint stores properties only.
const bindings=new Map();
const windows=[false,true,false], ping={}, region={}, marker={};
Object.assign(api,{
  IntToString:String,DataTableSetText:(_,k,v)=>bindings.set(k,v),DataTableGetText:(_,k)=>bindings.get(k),
  DataTableSetTimer:(_,k,v)=>bindings.set(k,v),DataTableGetTimer:(_,k)=>bindings.get(k),
  DataTableSetInt:(_,k,v)=>bindings.set(k,v),DataTableGetInt:(_,k)=>bindings.get(k),
  DataTableValueExists:(_,k)=>bindings.has(k),
  TimerWindowCreate:()=>3,TimerWindowSetTitle:(_,v)=>api.title=v,TimerWindowShowBorder:(_,v)=>api.border=v,
  PlayerType:()=>1,PlayerStatus:()=>1,c_playerTypeUser:1,c_playerStatusActive:1,
  PlayerGroupSingle:p=>p,TimerWindowVisible:(_,p)=>windows[p],TimerWindowShow:(_,p,v)=>windows[p]=v,
  Point:(x,y)=>[x,y,0,0],PointGetX:p=>p[0],PointGetY:p=>p[1],
  RegionGetAttachUnit:r=>r.host??null,RegionGetCenter:r=>r.center,
  UnitIsValid:u=>!!u,UnitIsAlive:u=>!u.dead,UnitGetPosition:u=>u.pos,
  DataTableSetString:(_,k,v)=>bindings.set(k,v),
  RegionAttachToUnit:(r,u,p)=>{r.host=u;if(u)r.center=[u.pos[0]+p[0],u.pos[1]+p[1]]},
  RegionGetOffset:r=>r.point,RegionSetOffset:(r,v)=>r.point=v,
  ums_mask:v=>v,ums_fromMask:v=>v,
  MarkerGetCastingPlayer:m=>m.player,MarkerGetCastingUnit:m=>m.unit,
  MarkerSetCastingPlayer:(m,p)=>m.player=p, MarkerSetCastingUnit:(m,u)=>m.unit=u
});
for(const key of ['Match','Mismatch']){
 api['MarkerGet'+key+'Flag']=(m,i)=>m[key][i];
 api['MarkerSet'+key+'Flag']=(m,i,v)=>m[key][i]=v;
}
for(const prop of ['Position','Color','Unit','PlayerGroup','Tooltip','Depth','Scale','Rotation','Duration','Visible']){
 api[(prop==='Visible'?'PingIs':'PingGet')+prop]=()=>ping[prop];
 api['PingSet'+prop]=(_,v)=>ping[prop]=v;
}
const tracked=trackedSource;
for(const [,name,args,body] of tracked.matchAll(/^\w+ (UMSX_(?:TimerWindow\w+|WindowBorder))\(([^)]*)\) (\{[^]*?^\})/gm)){
 vm.runInNewContext('function '+name+'('+args.replace(/\w+ (\w+)/g,'$1')+') '+body.replace(/^    (?:int|string) /gm,'    let '),api);
}
api.UMSX_TimerWindowCreate(null,'Original',true,false);
api.UMSX_TimerWindowShowBorder(3,false);
const source=fs.readFileSync('mod/Values.galaxy','utf8');
for(const [,name,args,body] of source.matchAll(/^void (UMS_\w+State)\(([^)]*)\) (\{[^]*?^\})/gm)){
 vm.runInNewContext('function '+name+'('+args.replace(/\w+ (\w+)/g,'$1')+') '+body.replace(/^    (?:int|string|unit|point|color|playergroup) /gm,'    let '),api);
}
region.point=values.Point;
Object.assign(ping,{Position:values.Point,Color:values.Color,Unit:units[2],PlayerGroup:2,Tooltip:'ping',Depth:1,Scale:2,Rotation:9,Duration:15.5,Visible:true});
Object.assign(marker,{unit:units[2],player:1,Match:[true,false,true,false],Mismatch:[false,true,false,true]});
const live=save=>{
 api.UMS_WindowState('window',3,save);
 api.UMS_PingState('ping',4,save);
 api.UMS_RegionState('region',region,save);
 api.UMS_MarkerState('marker',marker,save);
};
live(true);
api.UMSX_TimerWindowSetTitle(3,"Future");
api.UMSX_TimerWindowShowBorder(3,true);
windows[1]=false;ping.Visible=false;region.point=null;marker.Match.fill(false);marker.unit=null;
live(false);
assert.deepEqual(windows,[false,false,true]);
assert.equal(api.title,'Original');
assert.equal(api.border,false);
api.UMSX_TimerWindowSetTitle(3,'');
api.UMS_WindowState('empty',3,true);
api.UMSX_TimerWindowSetTitle(3,'Changed');
api.UMS_WindowState('empty',3,false);
assert.equal(api.title,'');
assert.deepEqual(region.point,values.Point);
assert.equal(ping.Visible,true);
assert.equal(marker.player,2);assert.equal(marker.unit,units[2]);assert.equal(marker.Match[2],true);
console.log('PASS existing timer window, ping, region and marker');

// A remapped group is compared with the destination mask, including zero.
const savedPing={...ping,Unit:null,Tooltip:""};
api.ums_fromMask=m=>m===2?4:m;
Object.assign(ping,savedPing);
api.UMS_PingState('free',4,true);
for(let i=0;i<100;i++){
 Object.assign(ping,{Position:[90,80],Color:[1,0,0,0],PlayerGroup:0,Tooltip:'future',Depth:0,Scale:0,Rotation:0,Duration:1,Visible:false});
 api.UMS_PingState('free',4,false);
 assert.deepEqual(ping,{...savedPing,PlayerGroup:4});
 assert(!bindings.has('UMS.VerifyError')&&!bindings.has('UMS.FieldReport'));
}
// An explicit zero and a checkpoint predating duration capture differ.
store.delete('FfreeDuration');
ping.Duration=42;
api.UMS_PingState('free',4,false);
assert.equal(ping.Duration,42);
store.set('FfreeDuration','0');
api.UMS_PingState('free',4,false);
assert.equal(ping.Duration,0);
store.set('FfreeDuration',String(savedPing.Duration));
for(const [prop,bad] of Object.entries({PlayerGroup:2,Position:[2,4],Color:[0,1,.5,0],Depth:0,Scale:0,Rotation:0,Duration:0})){
 const fn='PingSet'+prop,original=api[fn];
 api[fn]=()=>{ping[prop]=bad};
 api.UMS_PingState('free',4,false);
 const report=prop==='PlayerGroup'?'UMS.VerifyError':'UMS.FieldReport';
 assert.match(bindings.get(report),/mismatch free/);
 bindings.delete(report);
 api[fn]=original;
}
for(const invalid of [{Unit:{id:99}},{Position:null}]){
 Object.assign(ping,savedPing,invalid);
 api.ums_writeFailed=false;
 api.UMS_PingState('invalid',4,true);
 assert(api.ums_writeFailed&&!store.has('Rinvalid'));
 assert.match(bindings.get('UMS.Block'),/invalid/);
 bindings.delete('UMS.Block');
}
api.ums_writeFailed=false;
api.ums_fromMask=v=>v;
console.log('PASS marker rollback x100, remapped recipients, ignored writes and invalid captures');
const attached={host:units[2],center:[81.5,114],point:[61.5,94,0,0]};
units[2].pos=[80.5,112];
api.UMS_RegionState('follow',attached,true);
for(let i=0;i<100;i++){
 units[2]={id:2,pos:[80.5+i,112]};
 attached.host=null;
 api.UMS_RegionState('follow',attached,false);
 assert.equal(attached.host,units[2]);
 assert.deepEqual(attached.center,[81.5+i,114]);
 api.UMS_RegionState('region',attached,false);
 assert.equal(attached.host,null);
 assert.deepEqual(attached.point,values.Point);
}
assert.equal(bindings.has('UMS.VerifyError'),false);
const move=api.RegionSetOffset;
api.RegionSetOffset=()=>{};
api.UMS_RegionState('region',{point:[500,500]},false);
assert.match(bindings.get('UMS.VerifyError'),/Region offset mismatch/);
api.RegionSetOffset=move;
const attach=api.RegionAttachToUnit;
api.RegionAttachToUnit=(r,u)=>{r.host=u;r.center=[0,0]};
api.UMS_RegionState('follow',attached,false);
assert.match(bindings.get('UMS.VerifyError'),/attachment offset mismatch/);
api.RegionAttachToUnit=attach;
bindings.delete('UMS.VerifyError');
const replacement={id:99};
attached.host=replacement;
units[2]=null;
api.UMS_RegionState('follow',attached,false);
assert.equal(attached.host,replacement);
assert.match(bindings.get('UMS.VerifyError'),/Missing restored region host/);
attached.host={id:0};
api.UMS_RegionState('unknown',attached,true);
assert.match(bindings.get('UMS.Block'),/Missing region host/);
console.log('PASS region host rebind and detach x100, local center, missing host diagnostics');
