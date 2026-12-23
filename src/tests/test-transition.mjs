// Run the transition helpers against controlled time and simulated engine calls.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const read=n=>fs.readFileSync('mod/'+n+'.galaxy','utf8');
const core=read('Core'),ui=read('Interface'),bank=read('Bank');
const funcs=['ums_hold','ums_step','ums_finishScreen','ums_select'];
const code=funcs.map(n=>(n==='ums_hold'?core:ui).match(new RegExp('void '+n+'\\([^)]*\\) \\{[^]*?\\n\\}'))[0]).join('\n')
.replace(/^void (\w+)\(([^)]*)\)/gm,(_,name,a)=>'function '+name+'('+a.replace(/\w+ (\w+)/g,'$1')+')')
.replace(/^    (fixed|string|playergroup|int|text) /gm,'    let ');
for(const saving of [true,false]){
 const trace=[],captions={};
 const api={ums_profile(){},ums_backup:false,ums_holdActive:false,ums_screen:false,ums_visible:false,ums_saving:saving,ums_loading:!saving,
  ums_users:1,ums_dialog:2,ums_progress:3,ums_shade:4,ums_bg:5,ums_loadingPanel:6,ums_heading:7,ums_status:8,ums_percent:9,ums_fill:10,
  ums_note:11,ums_versionLabel:12,ums_stageName:13,ums_stats:14,ums_detail:15,ums_load:16,ums_browsing:[],ums_mode:1,
  c_maxPlayers:4,ums_human:p=>p!==2,CameraLockInput:(p,v)=>{assert.notEqual(p,2);assert.equal(v,true)},
  c_timeReal:1,GameIsMissionTimePaused:()=>false,GameTimeOfDayIsPaused:()=>true,AITimeIsPaused:()=>false,
  GameSetMissionTimePaused:v=>trace.push(['time',v]),GameTimeOfDayPause:()=>assert.fail('pre-paused day changed'),
  AITimePause:v=>trace.push(['ai',v]),UnitPauseAll:v=>trace.push(['units',v]),ums_maskHud:v=>trace.push(['HUD',v]),
  DialogSetVisible(){},PlayerGroupAll:()=>1,DialogControlFadeTransparency:(c,p,t,a)=>trace.push(['fade',c,t,a]),
  ums_caption:(c,p,v)=>captions[c]=v,UMSX_UI:String,StringToText:String,ums_num:String,DialogControlSetSize:(c,p,w,h)=>trace.push(['bar',w,h]),
  Wait:(t,k)=>{assert.equal(k,1);assert(api.ums_holdActive);trace.push(['wait',t])},
  ums_selected:[],ums_total:2,ums_row:(p,i)=>i,ums_banks:[0,1],ums_preview:()=>1,ums_section:i=>i,PlayerGroupSingle:p=>p,
  ums_clock:String,ums_number:Number,DialogControlSetEnabled(){},
  BankKeyExists:(b,i,k)=>k==='description'&&i===1,
  BankValueGetAsString:(b,i,k)=>k==='description'?(i===1?'Это первое сохранение':''):'1'};
 Object.assign(api,{UMSX_Gray:v=>trace.push(["gray",v]),UMSX_Hold(){},UMSX_SnapshotPauses(){},UMSX_ReleasePauses(){},ums_holdRegistered(){},ums_fire(){}});
 vm.runInNewContext(code,api);
 api.ums_hold(true);api.ums_step(saving?1:19,'Start');api.ums_step(80,'Scenario');api.ums_step(90,'View');api.ums_step(100,'End');
 assert.ok(trace.some(e=>e[0]==='fade' && e[1]===5 && e[3]===15));
 assert.deepEqual(trace.filter(e=>e[0]==='fade' && e[1]===5).slice(-3).map(e=>e[3]),[15,7.5,0]);
 if(saving) assert.ok(trace.findIndex(e=>e[0]==='gray' && e[1]) < trace.findIndex(e=>e[0]==='wait'));
 assert.equal(captions[9],'100 %');assert.equal(captions[7],saving?'Checkpoint saved':'Mission restored');
 api.ums_finishScreen();
 const end=trace.findIndex(e=>e[0]==='bar'&&e[1]===960);
 assert(end>0);assert(trace.slice(end).some(e=>e[0]==='fade'&&e[1]===5&&e[3]===100));
 assert.deepEqual(trace.filter(e=>e[0]==='gray').map(e=>e[1]),[true,false]);
 assert.deepEqual(trace.at(-1),['units',false]);assert(!api.ums_screen);
 api.ums_select(1,1);assert.equal(captions[11],'Это первое сохранение');
 api.ums_select(1,2);assert.equal(captions[11],'No description');
}
assert(bank.includes('ums_put("description",description)'));
assert(bank.includes('UMS_SaveStageWithDescription(stage,title,"")'));
console.log('PASS save/load, pre-paused daylight, full progress before fade and release, empty notes');


// Exercise the real validation branch without writing to a bank.
const validation=bank.split("void UMS_SaveStageWithDescription(")[1].split("    ums_busy=true;")[0]
 .split("{").slice(1).join("{").replace(/^    (int|string) /gm,"    let ");
const reasons=new Set();
for (const state of [
 {stage:0},{open:false},{ums_broken:true},{ums_allowed:false},
 {ums_pending:true},{ums_visible:true},{ums_busy:true},
 {ums_busy:true,ums_loading:true},{ums_busy:true,ums_saving:true},{ums_lead:0},{}
]) {
 let error="",ready=false;
 const env={stage:1,ums_broken:false,ums_allowed:true,ums_pending:false,
  ums_visible:false,ums_busy:false,ums_loading:false,ums_saving:false,ums_lead:1,
  UMS_IsOpen:()=>state.open!==false,ums_roster(){},ums_fail:s=>{error=s},accept:()=>{ready=true},...state};
 vm.runInNewContext("(function(){"+validation+"\naccept();})()",env);
 if (Object.keys(state).length) {
  assert(!ready && error && !reasons.has(error),JSON.stringify(state));
  reasons.add(error);
 } else assert(ready && !error);
}
assert.equal(reasons.size,10);
console.log("PASS ten distinct save refusal reasons and live acceptance path");
