import {trackedSource} from "./tracked-source.mjs";
// Exercise actual Galaxy with separate source/destination sound handles.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

// Compare against the delivered code before running the trusted templates.
// Never execute a map's arbitrary script inside the test process.
const normalize=s=>s.replaceAll("\r\n","\n").trim();
const packed=process.argv[2] ? normalize(fs.readFileSync(process.argv[2],"utf8")) : null;
const src=trackedSource;
let last;
const bank=new Map();
const a={
  uxSoundCapacity:Number(src.match(/const int uxSoundCapacity=(\d+);/)[1]),uxHeld:true,uxSceneFrozen:false,uxSceneStamp:0,uxWriteoutHeld55:0,uxSkipped:0,c_maxPlayers:3,uxSoundWatch:1,uxNewSound:-1,
  GameGetMissionTime:()=>20,IntToString:String,UMS_GetMappedPlayer:p=>3-p,
  PlayerGroupEmpty:()=>[],PlayerGroupCopy:p=>p.slice(),PlayerGroupHasPlayer:(pg,p)=>pg.includes(p),
  PlayerGroupAdd:(pg,p)=>pg.push(p),SoundLastPlayed:()=>last,TriggerExecute(){},
  SoundPlayForPlayer(link,owner,pg,volume,offset){last={link,owner,pg,volume,offset};},
  SoundPlayAtPointForPlayer(link,owner,pg,where,height,volume,offset){last={link,owner,pg,where,height,volume,offset};},
  UnitIsValid:h=>h.valid,UnitGetPosition:h=>h.pos,ums_uid:h=>h.id,
  SoundPlayOnUnitForPlayer(link,owner,pg,host,height,volume,offset){last={link,owner,pg,host,height,volume,offset};},
  c_soundOffsetEnd:1,SoundSetVolume:(s,v)=>s.volume=v,
  SoundSetPosition:(s,p,h)=>Object.assign(s,{where:p,height:h}),
  SoundSetOffset:(s,t,origin)=>Object.assign(s,{offset:t,origin}),
  SoundAttachUnit:(s,h,z)=>Object.assign(s,{host:h,height:z}),
  SoundStop:s=>{s.stopped=true;}, SoundPause:(s,v)=>{s.paused=v;}
};
for(const name of ["SoundFromEnd","SoundEndOffset","SoundHost","SoundPoint","SoundHeight","Sound","SoundPaused","SoundLink","SoundStart","SoundVolume","Listeners",
                   "Speaker","ReplayedSound","CaptionPending","CaptionEnd","Transmission","Caption"])
  a["ux"+name]=Array(a.uxSoundCapacity).fill(null);
for(const [type,def] of [["Unit",null],["Point",null],["Real",0],["SoundLink",null],["Int",0],["Bool",false],["Text",""]]){
  a["UMS_Save"+type]=(k,v)=>bank.set(k,v);
  a["UMS_Load"+type]=k=>bank.get(k)??def;
}
for(const name of ["SceneNow","WriteoutTime","SoundStop","SoundStopAllTriggerSounds","SoundDone","SoundPause","SoundSetVolume","SoundSetOffset","SoundSetPosition","SoundAttachUnit","HoldScene","RecordSound","SoundPlayOnUnit","SoundPlayOnUnitForPlayer","SoundPlayAtPoint","SoundPlayAtPointForPlayer","SoundSlot","ReplayedSound","SoundPlayForPlayer","SoundPlay","SceneIO"]){
  const body=src.match(new RegExp("^\\w+ UMSX_"+name+"\\(([^)]*)\\) \\{[^]*?^\\}","m"));
  assert(body,name);
  if(packed) assert.equal(packed.split(normalize(body[0])).length,2,"Missing or duplicate packed "+name);
  const js=body[0].replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,p)=>"function "+n+"("+p.replace(/\w+ (\w+)/g,"$1")+")")
    .replace(/^(\s*)(int|playergroup|string|bool|point|fixed|unit|sound) /gm,"$1let ");
  vm.runInNewContext(js,a);
}
bank.set("Audio25",1);
a.UMSX_SoundPlay("ended",[1],1,0);
a.UMSX_SoundPlay("music",[1],0.7,3);
const active=last;
assert.equal(active.owner,3);
a.uxSound[0]=null;
const slot=a.UMSX_SoundSlot(active);
assert.equal(slot,2);
a.UMSX_SceneIO(true);
for(let n=0;n<100;n++){
  a.UMSX_SceneIO(false);
  assert.notEqual(active,last);
  assert.equal(a.UMSX_ReplayedSound(slot),last);
  assert.deepEqual(last.pg,[2]);
  assert.equal(last.offset,3);
  assert.equal(last.volume,0.7);
  assert.equal(last.owner,3);
  assert.equal(a.UMSX_ReplayedSound(0),null);
}
assert.equal(a.uxSkipped,0);
assert.equal(a.UMSX_SoundSlot({}),-1);
assert.equal(a.UMSX_ReplayedSound(-1),null);
assert.equal(a.UMSX_ReplayedSound(33),null);
bank.clear();
a.UMSX_SceneIO(false);
assert.equal(a.UMSX_ReplayedSound(slot),null);
assert.equal(a.uxSkipped,4);
bank.set("Audio25",1);
a.UMSX_SoundPlayAtPoint("pos",[1],{x:12,y:14},2.75,0.8,1.25);
const pos=a.UMSX_SoundSlot(last);
a.UMSX_SceneIO(true);
a.UMSX_SceneIO(false);
assert.equal(a.UMSX_ReplayedSound(pos).paused,true);
a.UMSX_HoldScene(false);
assert.deepEqual(a.UMSX_ReplayedSound(pos),{paused:false,link:"pos",owner:3,pg:[2],where:{x:12,y:14},height:2.75,volume:0.8,offset:1.25});
console.log("PASS sound references survive slot compaction x100, player remap, null, stale and invalid IDs");

const source={valid:true,id:77,pos:{x:1,y:2}};
a.UMSX_SoundPlayOnUnit("alarm",[1],source,2,70,0.5);
const beacon=a.UMSX_SoundSlot(last);
source.pos={x:3,y:4};
bank.clear();
bank.set("Audio25",1);
a.UMSX_SceneIO(true);
const restored={...source};
a.UMS_LoadUnit=k=>bank.get(k)===source?restored:null;
a.UMSX_SceneIO(false);
assert.equal(a.UMSX_ReplayedSound(beacon).host,restored);
restored.valid=false;
a.UMSX_SceneIO(false);
assert.deepEqual(a.UMSX_ReplayedSound(beacon).where,{x:3,y:4});
console.log("PASS moving sound remaps host or falls back to its saved position");

a.uxSound.fill(null);
a.uxHeld=true;
bank.clear();bank.set("Audio25",1);
a.UMS_LoadUnit=k=>bank.get(k)??null;
a.UMSX_SoundPlay("edited",[1],1,0);
const edit=last;
const mobile={id:89,valid:true,pos:{x:1,y:3}};
a.UMSX_SoundSetVolume(edit,0.42);
a.UMSX_SoundAttachUnit(edit,mobile,4);
a.UMSX_SoundPause(edit,true);
a.UMSX_SoundSetOffset(edit,3.75,0);
a.GameGetMissionTime=()=>50;
a.UMSX_SceneIO(true);
a.UMSX_SceneIO(false);
assert.equal(last.volume,0.42);
assert.equal(last.offset,3.75);
assert.equal(last.host,mobile);
assert.equal(last.height,4);
a.UMSX_SoundSetPosition(last,{x:7,y:8},1.5);
a.UMSX_SoundSetOffset(last,1.25,1);
bank.clear();bank.set("Audio25",1);
a.UMSX_SceneIO(true);
a.UMSX_SceneIO(false);
assert.equal(last.origin,1);
assert.equal(last.offset,1.25);
assert.equal(last.host,undefined);
assert.deepEqual(last.where,{x:7,y:8});
assert.equal(last.height,1.5);
console.log("PASS changed volume, attached speaker, position, paused seek and end-relative replay");

a.uxSound.fill(null);
bank.clear();bank.set("Audio25",1);
assert.ok(a.uxSoundCapacity>=128);
for(let i=0;i<a.uxSoundCapacity;i++){
  a.UMSX_SoundPlay("track"+i,[1],0.8,2);
  assert.equal(a.UMSX_SoundSlot(last),i+1);
}
const saved=a.uxSkipped;
a.UMSX_SoundPlay("overflow",[1],1,0);
assert.equal(a.uxSkipped,saved+1);
a.UMSX_SoundAttachUnit(a.uxSound[80],{valid:false},1);
assert.equal(a.uxSkipped,saved+2);
assert.equal(a.uxSound[80].host,undefined);
a.uxSound[2]=null;
a.UMSX_SceneIO(true);
for(let n=0;n<100;n++){
  a.UMSX_SceneIO(false);
  for(let i=0;i<a.uxSoundCapacity;i++){
    if(i===2) assert.equal(a.uxReplayedSound[i],null);
    else assert.equal(a.UMSX_ReplayedSound(i+1).link,"track"+i);
  }
}
console.log("PASS sparse 128-track replay x100, overflow and retired host");

// Saving at t=20 and releasing at t=65 must not consume 45 seconds of playback.
a.uxSound.fill(null);
a.uxHeld=false;
a.UMSX_HoldScene(false);
a.GameGetMissionTime=()=>20;
a.uxCaptionEnd.fill(0);
a.uxCaptionEnd[1]=27;
a.uxCaption[1]="Ready";
a.uxTransmission.fill(0);
const messages=[];
a.UIDisplayMessage=(group,area,text)=>messages.push([group,area,text]);
a.PlayerGroupSingle=p=>[p];
a.c_messageAreaSubtitle=1;
a.UMS_GetMappedPlayer=p=>p===1 ? 2 : 0;
a.UMSX_SoundPlay("loop",[1,2],1,2);
a.UMSX_SoundPlay("paused",[1],1,8);
a.UMSX_SoundPause(last,true);
a.uxHeld=true;
a.UMSX_HoldScene(true);
const frozenWriteout=a.UMSX_WriteoutTime();
a.GameGetMissionTime=()=>54;
assert.equal(a.UMSX_WriteoutTime(),frozenWriteout);
bank.clear();bank.set("Audio25",1);
a.UMSX_SceneIO(true);
assert.equal(bank.get("Fx25_0t"),2);
assert.equal(bank.get("Fx25_1t"),8);
a.UMSX_SceneIO(false);
assert.deepEqual(a.UMSX_ReplayedSound(1).pg,[2]);
a.GameGetMissionTime=()=>65;
a.uxHeld=false;
a.UMSX_HoldScene(false);
assert.deepEqual(messages,[[[2],1,"Ready"]]);
assert.equal(a.uxCaptionEnd[2],72);
a.GameGetMissionTime=()=>68;
assert.equal(a.UMSX_WriteoutTime(),frozenWriteout+3);
bank.clear();
a.UMSX_SceneIO(true);
assert.equal(bank.get("Fx25_0t"),5);
assert.equal(bank.get("Fx25_1t"),8);
console.log("PASS checkpoint hold excludes elapsed IO, preserves authored pause and drops unmapped listeners");

// Run the extra native-adapter checks against the real compacting SceneIO.
const replay=fs.readFileSync(new URL("../ums_scenario/galaxy/SoundReplay50.galaxy",import.meta.url),"utf8");
if(packed) assert.equal(packed.split(normalize(replay)).length,2,"Missing or duplicate sound verification");
vm.runInNewContext(replay
  .replace(/^(?:bool|int) (UMSF50_\w+)\(([^)]*)\)/gm,(_,name,args)=>
    "function "+name+"("+args.replace(/\w+ (\w+)/g,"$1")+")")
  .replace(/^(\s*)(int|playergroup|string|point) /gm,"$1let "),a);
const loadInt=a.UMS_LoadInt;
Object.assign(a,{
  SoundLinkId:s=>s.id,SoundLinkAsset:s=>s.asset,
  UMS_LoadString:k=>bank.get(k)?.id??"",UMS_LoadInt:k=>bank.get(k)?.asset??loadInt(k),
  libA55E0401_gf_GuiGet:k=>{
    if(k.startsWith("I")) return String(bank.get(k.slice(1))??"");
    assert.ok(k.startsWith("B"));
    const v=bank.get(k.slice(1));
    return v===true?"1":v??"";
  },
  PointGetX:p=>p.x,PointGetY:p=>p.y,PointGetFacing:p=>p.facing,PointGetHeight:p=>p.z
});
a.uxSound.fill(null);
a.uxHeld=true;
bank.clear();bank.set("Audio25",1);
a.UMSX_SoundPlay({id:"done",asset:-1},[1],1,0);
a.UMSX_SoundPlayForPlayer({id:"loop",asset:2},1,[1,2],70,4);
a.UMSX_SoundPause(last,true);
a.UMSX_SoundPlayOnUnit({id:"tone",asset:-1},[1],mobile,1.5,35,0);
a.UMSX_SoundSetOffset(last,1.25,a.c_soundOffsetEnd);
a.uxSound[0]=null;
a.UMSX_SceneIO(true);
for(const [key,slot] of Object.entries({empty:0,expired:-1,first:2,alias:2,second:3,invalid:a.uxSoundCapacity+1})) {
  bank.set(key,slot);
  assert.equal(a.UMSF50_SoundAudience(key),key!=="invalid");
}
for(const bad of ["","0","-1","01","yes"]) {
  bank.set("Fx25_1a1",bad);
  assert.equal(a.UMSF50_SoundAudience("first"),false);
}
bank.set("Fx25_1a1",true);
for(const bad of ["", "06", 2, 4, 7]){
  bank.set("Fx25_1audience55",bad);
  assert.equal(a.UMSF50_SoundAudience("alias"),false);
}
bank.set("Fx25_1audience55",6);
assert.equal(a.UMSF50_SoundAudience("alias"),true);
a.UMSX_SceneIO(false);
const state=a.UMSF50_SoundState;
assert.equal(state("empty",null),0);
assert.equal(state("expired",null),1);
assert.equal(state("invalid",null),-1);
assert.equal(state("first",a.uxSound[0]),0);
assert.equal(state("alias",a.uxSound[0]),0);
assert.equal(state("second",a.uxSound[1]),0);
assert.equal(state("first",a.uxSound[1]),-1);
assert.equal(state("first",null),-1);
assert.equal(state("expired",a.uxSound[0]),-1);
for(const [field,wrong] of [
  ["Speaker",1],["Listeners",[1,2]],["Listeners",[]],["SoundVolume",99],
  ["SoundStart",99],["SoundPaused",false],["SoundLink",{id:"loop",asset:0}],
  ["SoundLink",{id:"else",asset:2}]
]){
  const values=a["ux"+field], before=values[0];
  values[0]=wrong;
  assert.equal(state("first",a.uxSound[0]),-1,field);
  values[0]=before;
}
a.uxSoundEndOffset[1]=0;
assert.equal(state("second",a.uxSound[1]),-1);
a.uxSoundEndOffset[1]=1.25;
a.uxSoundHost[1]=source;
assert.equal(state("second",a.uxSound[1]),-1);
mobile.valid=false;
a.UMSX_SceneIO(false);
assert.equal(state("second",a.uxSound[1]),0);
a.uxSoundPoint[1]={...mobile.pos,x:999};
assert.equal(state("second",a.uxSound[1]),-1);
a.uxReplayedSound[1]=null;
assert.equal(state("first",null),1);
console.log("PASS sound audience preflight, sparse replay aliases, remap, seek, spatial readback and expired references");

// Stop during the old waiter's lifetime, then immediately reuse the slot.
// The old waiter must not retire the replacement when it wakes up.
let stoppedAll=0;
a.SoundStopAllTriggerSounds=() => stoppedAll++;
a.uxSound.fill(null);
a.uxSceneFrozen=true;
a.uxSceneStamp=99;
a.UMS_GetMappedPlayer=p=>p;
a.c_soundOffsetEnd=1;
a.UMSX_SoundPlay({id:"old",asset:1},[1],1,0);
for(let n=0;n<100;n++){
  const prior=last;
  a.SoundWait=(value)=>{
    assert.equal(value,prior);
    a.UMSX_SoundStop(value,n%2===0);
    assert.equal(a.uxSound[0],null);
    assert.equal(value.stopped,true);
    bank.clear(); bank.set("Audio25",1);
    a.UMSX_SceneIO(true);
    assert(!bank.has("Fx25_0"));
    a.UMSX_SoundPlay({id:"next",asset:3},[1,2],66,2);
  };
  assert(a.UMSX_SoundDone(false,true));
  assert.equal(a.uxSound[0],last);
  assert.notEqual(last,prior);
  a.UMSX_SoundStop(prior,false);
  assert.equal(a.uxSound[0],last);
  a.UMSX_SceneIO(true);
  bank.set("voice",1);
  a.UMSX_SceneIO(false);
  assert.equal(state("voice",last),0);
  a.uxSoundStart[0]+=1;
  assert.equal(state("voice",last),-1);
  a.uxSoundStart[0]-=1;
}
a.UMSX_SoundPlay({id:"another",asset:1},[1],3,0);
a.UMSX_SoundStopAllTriggerSounds(true);
assert.equal(stoppedAll,1);
assert(a.uxSound.every(s=>s===null));
a.UMSX_SoundStop(null,false);
a.UMSX_SoundSetVolume(null,0);
a.UMSX_SoundPause(null,true);
console.log("PASS immediate retirement, old waiter, live clock, 100 slot reuses and stop-all");

// Validate the full source roster even for a seat which left the next game.
a.c_maxPlayers=16;
a.UMS_GetMappedPlayer=p=>p===15 ? 0 : 15-p;
for(const roster of [[],[15],[1,8,15],Array.from({length:15},(_,i)=>i+1)]){
  a.uxSound.fill(null);
  bank.clear();
  bank.set("Audio25",1);
  a.UMSX_SoundPlay({id:"roster",asset:1},roster,1,0);
  a.UMSX_SceneIO(true);
  bank.set("voice",1);
  assert.equal(bank.get("Fx25_0audience55"),roster.reduce((mask,p)=>mask+2**p,0));
  assert.equal(a.UMSF50_SoundAudience("voice"),true);
  const flag="Fx25_0a15";
  if(roster.includes(15)) bank.delete(flag);
  else bank.set(flag,true);
  assert.equal(a.UMSF50_SoundAudience("voice"),false);
  if(roster.includes(15)) bank.set(flag,true);
  else bank.delete(flag);
  a.UMSX_SceneIO(false);
  assert.equal(state("voice",last),0);
  assert.deepEqual(last.pg,roster.map(a.UMS_GetMappedPlayer).filter(Boolean));
}
console.log("PASS empty, sparse, full and departed listener rosters before remapping");
