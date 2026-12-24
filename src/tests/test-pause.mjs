import {trackedSource} from "./tracked-source.mjs";
// Run the actual Galaxy helpers with synchronized clocks and typed native stubs.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
const src=trackedSource;
const grid=()=>Array.from({length:16},()=>Array(64).fill(false));
let input="", playing=[],channels=[],music=[],table=new Map(),values=new Map();
const a={
  uxHeld:false,uxTimerSweep:false,uxFrozen:0,uxCount:0,uxFrozenTimer:[],uxWasPaused:[],uxTimers:[],
  uxChannel:grid(),uxMusic:grid(),uxCue:grid(),uxIndex:grid(),uxDefault:grid(),uxTrackPause:grid(),
  uxCharges:false,uxCooldowns:true,uxSkipped:0,c_maxPlayers:3,c_playerTypeUser:1,c_playerStatusActive:1,
  c_soundtrackCategoryAmbience:0,c_soundtrackCategoryMusic:1,c_messageAreaSubtitle:5,
  c_messageAreaDirective:3,c_messageAreaCinematic:6,c_triggerControlPropertyEditText:21,
  PlayerType:()=>1,PlayerStatus:()=>1,PlayerGroupSingle:p=>[p],PlayerGroupHasPlayer:(pg,p)=>pg.includes(p),
  StringSub:(s,i,j)=>s.slice(i-1,j),StringLength:s=>s.length,StringFind:(s,v)=>s.indexOf(v)+1,
  DialogControlGetPropertyAsString:(id,prop,p)=>{assert.equal(prop,21);return input},
  TimerIsPaused:t=>t.paused,TimerGetRemaining:t=>t.left,TimerPause:(t,b)=>t.paused=b,
  uxCrawlBirth:[],uxCrawlTitle:[],uxCrawlBody:[],uxCrawlEnd:[],uxCrawlType:[],CameraGetTarget:()=>null,UIHideTextCrawl(){},UIShowTextCrawl(){},
  locks:[],uxInputLocked:[],CameraLockInput:(p,v)=>a.locks[p]=v,UMSX_ReleaseModes(){},UMSX_HoldScene(){},uxMove:[0,0,0],uxEnd:[0,0,0],GameGetMissionTime:()=>0,UMSX_IndexedKeys:()=>0,DataTableValueCount:()=>0,DataTableValueExists:(_,k)=>table.has(k),
  SoundChannelPause:([p],i,v)=>channels[p+":"+i]=v,SoundtrackPause:([p],i,v)=>music[p+":"+i]=v,
  SoundtrackPlay:([p],c,n)=>playing.push([p,c,n]),SoundtrackStopCurrent(){},
  GamePauseAllCharges(){},GamePauseAllCooldowns(v){assert(v)},UIClearMessages(){},
  IntToString:String,UMS_GetMappedPlayer:p=>p,UMS_IsLoading:()=>false
};
for(const [type,def] of [['Real',0],['Text',''],['SoundLink',null],['String',''],['Int',0],['Bool',false]]){
 a['UMS_Save'+type]=(k,v)=>values.set(k,v);
 a['UMS_Load'+type]=k=>values.get(k)??def;
 a['DataTableSet'+type]=(_,k,v)=>table.set(k,v);
 a['DataTableGet'+type]=(_,k)=>table.get(k)??def;
}
for(const name of ['Name','HoldTimer','TimerPaused','SetTimerPause','FrozenIndex','Hold','SoundChannelPause',
 'Move','CameraApplyInfo','CameraPan','CameraLockInput','HoldCamera','CrawlIO','UIShowTextCrawl','UIHideTextCrawl','CameraIO','TrackMusic','SoundtrackPlay','SoundtrackStopCurrent','SoundtrackPause','MusicIO','Command']){
 const body=src.match(new RegExp('^\\w+ UMSX_'+name+'\\(([^)]*)\\) \\{[^]*?^\\}','m'));
 assert(body,name);
 const js=body[0].replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,p)=>'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+')')
  .replace(/^(\s*)(int|playergroup|string|bool|point|fixed) /gm,'$1let ');
 vm.runInNewContext(js,a);
}
for(const [s,v] of [['',''],['  ',''],['<c val="red">',''],['x\nY',''],['  Бой 7  ','Бой 7'],['Ё'.repeat(32),'Ё'.repeat(32)],['Я'.repeat(33),''],['Checkpoint 02','Checkpoint 02']]){
 input=s;assert.equal(a.UMSX_Name(1,1),v);
}
console.log('PASS plain Russian and English titles, length, whitespace and markup');
const live={paused:false,left:17},frozen={paused:true,left:8};
a.uxTimers=[live,frozen,live];a.uxCount=3;
a.UMSX_SoundChannelPause([2],6,true);
a.UMSX_SoundtrackPlay([1],1,'Song',3,2,true);
a.UMSX_SoundtrackPause([2],1,true,false);
for(let i=0;i<20;i++){
 a.UMSX_Hold(true);a.UMSX_Hold(true);
 assert.equal(a.uxFrozen,2);assert(live.paused && frozen.paused);
 assert(!a.UMSX_TimerPaused(live));assert(a.UMSX_TimerPaused(frozen));
 assert(channels['1:6'] && channels['2:6'] && music['1:1']);
 a.UMSX_SetTimerPause(live,false);assert(live.paused);
 a.UMSX_Hold(false);a.UMSX_Hold(false);
 assert(!live.paused && frozen.paused);assert(!channels['1:6'] && channels['2:6']);
 assert(!music['1:1'] && music['2:1']);
}
console.log('PASS timer aliases, prior pauses, two sound audiences and 20 hold/release cycles');
a.UMSX_Hold(true);a.UMSX_MusicIO(true);
a.UMSX_SoundtrackPlay([1],1,'Later',0,0,false);
a.UMSX_MusicIO(false);a.UMSX_Hold(false);
assert.deepEqual(playing.at(-1),[1,1,'Song']);assert(music['2:1']);
console.log('PASS music cue replacement and original audience pause');
let probes=0, count=0;
Object.assign(a,{c_gameCatalogAbil:1,UnitAbilityExists:()=>true,UnitGetOwner:u=>u.p,
 CatalogEntryScope:()=>'CAbilTrain',CatalogFieldValueCount:(_,id,path)=>path==='InfoArray'?2:count,
 CatalogFieldValueGet:()=>{probes++;return 'ValidUnit'}});
assert(!a.UMSX_Command({p:6},'GatewayTrain',0,1));assert.equal(probes,0);
count=1;assert(!a.UMSX_Command({p:6},'GatewayTrain',0,1));
assert(a.UMSX_Command({p:6},'GatewayTrain',0,2));assert(a.UMSX_Command({p:3},'GatewayTrain',0,2));
assert.equal(probes,2);
console.log('PASS empty train entry skipped before probe, cache scoped to player and pass');

let now=20;
const destinations=[];
Object.assign(a,{uxMove:[0,0,0],uxEnd:[],uxDestination:[],uxPan:[],uxVelocity:[],uxDecel:[],uxUseTarget:[],
 GameGetMissionTime:()=>now,CameraApplyInfo:(p,goal,time)=>destinations.push([p,goal,time]),
 CameraGetPitch:()=>1,CameraGetYaw:()=>2,CameraGetDistance:()=>3,CameraGetTarget:()=>[9,15],
 CameraSetValue(){},CameraPan(){},c_cameraValuePitch:1,c_cameraValueYaw:2,c_cameraValueDistance:3,
 UMS_SaveReal:a.UMS_SaveInt,UMS_LoadReal:a.UMS_LoadInt,
 UMS_SaveCameraInfo:a.UMS_SaveString,UMS_LoadCameraInfo:a.UMS_LoadString});
a.UMSX_CameraApplyInfo(1,'Landing',17,-1,10,true);now+=6;
a.UMSX_Hold(true);a.UMSX_CameraIO(true);a.UMSX_Hold(false);
assert.deepEqual(destinations.at(-1),[1,'Landing',11]);
now+=200;
a.UMSX_Hold(true);a.UMSX_CameraIO(false);a.UMSX_Hold(false);
assert.deepEqual(destinations.at(-1),[1,'Landing',11]);
console.log('PASS the camera target and remaining 11/17 seconds survive a later timeline');

a.UMSX_CameraLockInput(1,true);
a.UMSX_Hold(true);
a.UMSX_CameraIO(true);
a.UMSX_CameraLockInput(1,false);
assert.equal(a.locks[1],true);
a.UMSX_Hold(false);
assert.equal(a.locks[1],false);
a.UMSX_Hold(true);
a.UMSX_CameraIO(false);
a.UMSX_Hold(false);
assert.equal(a.locks[1],true);
console.log('PASS camera input locked throughout hold and explicit map lock restored');

const crawls=[];
Object.assign(a,{PlayerGroupHasPlayer:(pg,p)=>pg.includes(p), UIShowTextCrawl:(...args)=>crawls.push(args)});
a.UMSX_UIShowTextCrawl([1],"Act one","Continue the story",12,"birth","typing");
now+=5;
a.UMSX_Hold(true);
a.UMSX_CameraIO(true);
const before=destinations.length;
a.UMSX_CameraApplyInfo(1,'Unwanted',1,-1,10,true);
assert.equal(destinations.length,before);
a.UMSX_Hold(false);
assert.deepEqual(crawls.at(-1).slice(1),["Act one","Continue the story",7,"birth","typing"]);
a.UMSX_UIHideTextCrawl([1]);
now+=20;
a.UMSX_Hold(true);
a.UMSX_CameraIO(false);
a.UMSX_Hold(false);
assert.deepEqual(crawls.at(-1).slice(1),["Act one","Continue the story",7,"birth","typing"]);
const restoredCount=crawls.length;
now+=8;
a.UMSX_Hold(true);a.UMSX_Hold(false);
assert.equal(crawls.length,restoredCount);
console.log("PASS text crawl duration, audience, required sound links and expiry");

Object.assign(a,{
 DataTableGetTimer:(_,key)=>table.get(key),
 DataTableSetTimer:(_,key,t)=>table.set(key,t),
 DataTableValueRemove:(_,key)=>table.delete(key)
});
const clocks=Array.from({length:4128},(_,i)=>({left:10,paused:i%257===0}));
a.uxTimers=clocks.slice(0,2048);
a.uxCount=a.uxTimers.length;
a.UMSX_IndexedKeys=()=>clocks.length;
a.UMSX_IndexedKey=i=>"clock"+i;
a.c_dataTypeTimer=8;
a.DataTableValueType=()=>8;
clocks.forEach((v,i)=>table.set("clock"+i,v));
for(let turn=0;turn<2;turn++){
 a.UMSX_Hold(true);
 assert.equal(a.uxFrozen,clocks.length);
 assert(clocks.every(t=>t.paused));
 for(const i of [0,768,2048,4095,4096,4127])
  assert.equal(a.UMSX_TimerPaused(clocks[i]),i%257===0);
 const extra=clocks[2048];
 extra.paused=false;
 a.UMSX_SetTimerPause(extra,true);
 assert.equal(a.uxFrozen,clocks.length);
 assert(a.UMSX_TimerPaused(extra));
 a.UMSX_Hold(false);
 assert(clocks.every((t,i)=>t.paused===(i%257===0||i===2048)));
 assert(![...table.keys()].some(k=>k.startsWith("UMS.freeze.")));
 extra.paused=false;
}
console.log("PASS 4128 unique clocks, 2048 duplicate aliases, overflow intent change and release cleanup");
