// Exercise generated countdown code, including player remapping and old-window cleanup.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import vm from "node:vm";
const script = `
from ums_scenario.native import core
from ums_scenario.waits import wait_worker
from ums_scenario.compiler.frames import frame_io

def countdowns(text):
    return core.lower_timer_waits(text, "")

body="""
// Variable Declarations
// Variable Initialization
// Actions
if (!runActions) {return true;}
TimerStart(TimerCreate(), NextDuration(), false, c_timeGame);
TimerWindowCreate(TimerLastStarted(), Title(), true, false);
TimerWindowSetAnchor(TimerWindowLastCreated(), 4, 1, 2);
libNtve_gf_WaitForTimer(TimerLastStarted(), NextLimit(), true);
TimerWindowDestroy(TimerWindowLastCreated());
Reward(UnitLastCreated());
return true;
"""
assert countdowns(body)[1]==1
assert countdowns('// '+body.replace(chr(10),' '))[1]==0
assert countdowns(body.replace('TimerWindowSetAnchor','Unexpected'))[1]==0
worker,count,fields=wait_worker("gt_Demo",body,1)
assert count==1 and worker.count("NextLimit()")==worker.count("NextDuration()")==1
assert fields["unit"]==1
print(frame_io({1:("gt_Demo",worker,count,fields)},0))
`;
const source=execFileSync("python",["-c",script],{encoding:"utf8"});
const code=source.slice(0,source.indexOf("int uwEpoch;"))
 .replace(/^(\w+)\[(\d+)\] (\w+);/gm,(_,t,n,k)=>"var "+k+"=Array("+n+").fill("+(t==="timer"?"null":"0")+");")
 .replace(/^(void|int|bool) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>"function "+n+"("+p.replace(/\w+ (\w+)/g,"$1")+") {")
 .replace(/^(\s*)(int|fixed|string|bool) (\w+)/gm,"$1var $3");
const bank={},windows=new Map();
let serial=0;
const a={c_maxPlayers:4,TimerCreate:()=>({}),TimerStart:(t,d)=>Object.assign(t,{duration:d,time:0}),
 TimerPause:(t,b)=>t.pause=b,TimerIsPaused:t=>!!t.pause,TimerGetElapsed:t=>t.time,
 TimerGetRemaining:t=>t.duration-t.time,IntToString:String,StringToText:String,
 TimerWindowCreate:(t,title,show)=>{windows.set(++serial,{title,players:new Set(show?[1,2,3]:[])});return serial},
 TimerWindowSetAnchor:(id,...pos)=>windows.get(id).anchor=pos,
 TimerWindowVisible:(id,p)=>windows.get(id).players.has(p),
 TimerWindowShow:(id,p,b)=>windows.get(id).players[b?"add":"delete"](p),
 TimerWindowDestroy:id=>assert(windows.delete(id)),PlayerGroupSingle:p=>p,UMS_GetMappedPlayer:p=>4-p};
for(const t of ["Int","Real","Bool","Text"]){
 a["UMS_Save"+t]=(k,v)=>bank[k]=v;
 a["UMS_Load"+t]=k=>bank[k]??0;
}
vm.runInNewContext(code,a);
for(let i=1;i<=512;i++){
 assert.equal(a.UMSD_Start(40,0),i);
 a.UMSD_Create(i,"Window "+i,false,false);
 a.UMSD_Show(i,1,true);
 a.UMSD_SetAnchor(i,4,1,2);
 a.UMSD_Limit(i,20,i%2===0);
 a.udTimer[i].time=12;
}
a.udTimer[1].pause=true;
a.UMSD_Destroy(a.udWindow[3]);
a.UMSD_Hold(true);
a.UMSD_IO(true);
for(let j=0;j<100;j++){
 a.UMSD_IO(false);
 assert.equal(windows.size,511);
 assert(a.udTimer[2].pause);
 a.UMSD_Hold(false);
 assert(a.udTimer[1].pause);
 assert(!a.udTimer[2].pause);
 assert.equal(a.udWindow[3],0);
 assert.deepEqual(windows.get(a.udWindow[2]),{title:"Window 2",players:new Set([3]),anchor:[4,1,2]});
 for(const i of [1,2]){
  assert(a.UMSD_Pending(i));
  a.udTimer[i].time=8;
  assert(!a.UMSD_Pending(i));
 }
}
console.log("PASS 512 scoped timers x100 loads, elapsed and remaining thresholds, pause, anchor and audience");
