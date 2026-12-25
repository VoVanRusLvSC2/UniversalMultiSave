// Simulate actual F10 handlers against per-player UI state and occupied menu slots.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const ui=fs.readFileSync('mod/Interface.galaxy','utf8');
const part=(first,last)=>ui.slice(ui.indexOf(first),ui.indexOf(last,ui.indexOf(first)));
let code=part('void ums_overlaySeat(','void UMS_SetLoadingOverlay(')+part('void ums_seedName(','void ums_draw(')+part('int ums_row(','void ums_select(')+part('void ums_installMenu(','void ums_fadeIn(')+part('bool ums_waitForManualSave(','bool ums_onLeave(');
code=code.replace(/^(bool|void|int) (\w+)\(([^)]*)\) \{/gm,(_,type,name,args)=>'function '+name+'('+args.replace(/\w+ (\w+)/g,'$1')+') {')
         .replace(/^    (int|string|text|playergroup|bool) /gm,'    let ');
const occupied=new Set(['1:10',...Array.from({length:10},(_,i)=>'4:'+(i+1))]);
let who=1,slot=9,click=0,request;
let saved;
const layer={1:true,15:false};
let input='',paused=false;
let voting='yes', rounds=0, messages=[];
const api={ums_ballot:false,ums_votes:[],ums_prompt:80,ums_accept:81,ums_decline:82,ums_voteHeading:83,
 ums_question:84,ums_voteHint:85,ums_tally:86,ums_caption(){},ums_msg:s=>messages.push(s),
 PlayerGroupHasPlayer:(_,p)=>[1,4,15].includes(p), PlayerName:p=>'P'+p,c_timeReal:1,
 ums_choose:()=>true,ums_snapshotId:()=>"1:2",ums_approvedSnapshot:"",ums_get:()=>"Night",ums_preview:()=>1,ums_banks:{1:{}},ums_section:String,BankValueGetAsString:()=> 'Night',
 Wait(dt,clock){
   assert.equal(dt,.25);assert.equal(clock,1);assert(!paused);rounds++;
   const owner=who, action=click;
   function vote(p,yes){who=p;click=yes?81:82;api.ums_onClick(false,true)}
   vote(owner,false);vote(3,true); // duplicate and nonparticipant
   const other=[1,4,15].filter(p=>p!==owner);
   vote(other[0],true);vote(other[0],true);
   assert.equal(api.ums_yes,2);
   if(voting==='preempt') api.ums_clearBrowsers();
   if(voting==='no'||voting==='yes') vote(other[1],voting==='yes');
   who=owner;click=action;
 },ums_requestSerial:0,ums_waitReady:()=>true,ums_holdActive:false,ums_hold:v=>paused=v,PlayerGroupCount:()=>3,ums_users:0,
 ums_confirmClear:[],ums_draft:[],ums_clearButton:71,ums_error:'',ums_nameBox:21,UMSX_Name:()=>input.trim(),DialogControlSetEnabled(){},
 c_triggerControlPropertyEditText:21,DialogControlSetPropertyAsString:(_,prop,pg,value)=>input=value,
 ums_overlayCount:1,ums_overlays:[99],ums_masked:false,ums_overlayVisible:[0],
 DialogIsVisible:(id,p)=>layer[p],DataTableSetBool(){},DataTableValueExists:()=>false,ums_pageVerify:33,ums_pageWorld:30,ums_pageScenario:31,ums_pageLog:32,ums_tab:[],ums_report:11,ums_reportClose:12,ums_reportMore:13,PlayerGroupAll:()=>0,ums_cancel:true,
 ums_diag:9,ums_savingButton:10,ums_lead:1,ums_allowed:true,ums_title:"Demo",
 ums_num:String,ums_clock:String,FixedToInt:Math.floor,UMS_GetMissionTime:()=>123,
 UMS_SaveStageWithDescription:(...args)=>{saved=args;api.ums_clearBrowsers();api.ums_total++;const prior=api.ums_at;api.ums_at=i=>i===1?args[0]:prior(i-1)},
 c_maxPlayers:16,ums_human:p=>[1,4,15].includes(p),UMS_IsOpen:()=>true,
 ums_busy:false,ums_visible:false,ums_broken:false,ums_pending:false,
 ums_menuSlot:Array(16).fill(0),ums_browsing:Array(16).fill(false),ums_ascending:[],
 PlayerGroupSingle:p=>p,UIGameMenuItemVisible:(p,s)=>occupied.has(p+':'+s),
 UISetGameMenuItemVisible:(p,s,v)=>v?occupied.add(p+':'+s):occupied.delete(p+':'+s),
 UISetGameMenuItemText:(p,s,t)=>assert.equal(t,'Custom Save Settings'),
 EventPlayer:()=>who,EventGameMenuItemSelected:()=>slot,EventDialogControl:()=>click,
 UMSX_ButtonLabel:t=>t,UMSX_UI:t=>t,StringToText:t=>t,catalogScans:0,ums_catalog(){api.catalogScans++},ums_roster(){},ums_draw(p){api.ums_selected[p]=api.ums_row(p,1)},
 ums_total:3,ums_at:i=>[0,12,8,2][i],ums_selected:[],ums_back:1,ums_sort:2,ums_quit:3,
 ums_load:4,ums_list:5,ums_dialog:6,ums_shade:7,ums_bg:8,DialogControlFadeTransparency(){},
 DialogControlSetVisible(){},DialogSetVisible(id,p,show){if(id===99)layer[p]=show},ums_request:(...args)=>request=args
};
vm.runInNewContext(code,api);
api.ums_installMenu(true);
assert.equal(api.ums_menuSlot[1],9);assert.equal(api.ums_menuSlot[4],0);assert.equal(api.ums_menuSlot[15],10);
slot=10;api.ums_onMenu(false,true);assert(!api.ums_browsing[1]);
slot=9;api.ums_onMenu(false,true);assert.equal(layer[1],false);assert(api.ums_browsing[1]);assert(!api.ums_browsing[15]);
who=15;slot=10;api.ums_onMenu(false,true);assert.equal(api.catalogScans,0);click=2;api.ums_onClick(false,true);
assert.equal(api.ums_selected[1],12);assert.equal(api.ums_selected[15],2);
voting='no';click=10;api.ums_onClick(false,true);assert.equal(saved,undefined);assert.match(messages.pop(),/declined/);
api.ums_onMenu(false,true);click=4;voting='timeout';rounds=0;api.ums_onClick(false,true);
assert.equal(request,undefined);assert.equal(rounds,120);assert.match(messages.pop(),/timed out/);
api.ums_onMenu(false,true);voting='preempt';api.ums_onClick(false,true);assert.equal(request,undefined);
api.ums_onMenu(false,true);voting='yes';api.ums_onClick(false,true);assert.deepEqual(request,[2,false,0]);
api.ums_onMenu(false,true);input='Nonleader';click=10;api.ums_onClick(false,true);assert.equal(saved[1],input);
saved=undefined;api.ums_total=3;api.ums_at=i=>[0,12,8,2][i];
who=1;slot=9;api.ums_onMenu(false,true);who=15;slot=10;api.ums_onMenu(false,true);

click=1;api.ums_onClick(false,true);assert(!api.ums_browsing[15]);assert(api.ums_browsing[1]);
who=1;click=10;assert.equal(api.ums_draft[1],'Checkpoint 13');input='';api.ums_onClick(false,true);assert.equal(saved,undefined);
input=' Оборона ';api.ums_onClick(false,true);assert.equal(saved[0],13);assert.equal(saved[1],'Оборона');
assert(!api.ums_browsing[1]);assert.equal(api.ums_draft[1],'');assert(!paused);
slot=9;api.ums_at=()=>0;api.ums_onMenu(false,true);input='Landing';api.ums_onClick(false,true);assert.equal(saved[0],1);
api.ums_clearBrowsers();assert.deepEqual(layer,{1:true,15:false});api.ums_pending=true;api.ums_onMenu(false,true);assert(!api.ums_browsing[15]);
api.ums_installMenu(false);assert(occupied.has('1:10'));assert.equal(occupied.size,11);
console.log('PASS F10: occupied slots, personal sorting, proposal, cancel, busy vote and cleanup');

// Use the real catalog and list rendering code with simulated player banks.
const bank=fs.readFileSync('mod/Bank.galaxy','utf8');
const lib=bank.slice(bank.indexOf('string ums_slot('),bank.indexOf('bool ums_valid('))+part('void ums_select(','void ums_installMenu(');
const rows=[],idx={};
api.ums_preview=n=>api.ums_best(n,0);
Object.assign(api,{
 ums_pending:false,ums_mode:1,ums_exit:false,ums_map:'Mission',ums_version:1,ums_total:0,
 ums_banks:{1:{SYSTEM:{}},4:{},15:{},17:{},20:{},31:{}},BankKeyCount:(b,s)=>Object.keys(b[s]).length,ums_prefix:()=>api.ums_map+'_V12_1_S',ums_section:i=>api.ums_prefix()+i,
 BankSectionCount:b=>Object.keys(b).length,BankSectionName:(b,j)=>Object.keys(b)[j],BankSectionExists:(b,s)=>s in b,
 BankValueGetAsString:(b,s,k)=>b[s][k],BankKeyExists:(b,s,k)=>k in b[s],StringFind:(s,v)=>s.indexOf(v)+1,
 ums_overlayCount:0,DataTableSetBool(){},DataTableValueExists:()=>false,DataTableSetInt:(_,k,v)=>idx[k]=v,DataTableGetInt:(_,k)=>idx[k],DataTableValueRemove:(_,k)=>delete idx[k],
 ums_number:Number,ums_caption(){},ums_label:22,ums_note:23,ums_versionLabel:24,ums_stageName:25,ums_stats:26,ums_detail:27,
 DialogControlRemoveAllItems:()=>rows.length=0,DialogControlAddItem:(_,p,s)=>rows.push(s),DialogControlSelectItem(){},
 DialogControlSetEnabled(){},DialogControlSetPropertyAsText(){},c_triggerControlPropertyTooltip:11,c_triggerControlPropertyText:1,
 UMS_SaveStageWithDescription(n,title,description){
  api.ums_clearBrowsers();
  for(const b of Object.values(api.ums_banks)) b[api.ums_section(n)]={map:api.ums_map,format:'12',Ready:'13',version:'1',count:'32',Check:'42',stage:String(n),title,description,users:'3',time:'10',rev:'1',stamp:'2'};
  api.ums_catalog(); // Mirrors the bank commit callback.
 }
});
vm.runInNewContext(lib.replace(/^(bool|void|int|string) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
.replace(/^    (int|playergroup|string|bank|text) /gm,'    let '),api);
api.ums_installMenu(true);
who=1;slot=9;click=10;
api.ums_onMenu(false,true);
for(let i=1;i<=5;i++){
 input='Первый этап';
 api.ums_onClick(false,true);
 assert(!api.ums_browsing[1]);api.ums_onMenu(false,true);
 assert.equal(rows.length,i);assert.equal(api.ums_selected[1],i);assert(rows[0].startsWith('Первый этап '));assert(!rows[0].includes('#'));
}
api.ums_clearBrowsers();
api.ums_map='Other';api.ums_catalog();api.ums_onMenu(false,true);assert.equal(rows.length,0);
input='Landing';api.ums_onClick(false,true);api.ums_onMenu(false,true);assert.equal(rows.length,1);
api.ums_clearBrowsers();api.ums_map='Mission';api.ums_catalog();api.ums_onMenu(false,true);assert.equal(rows.length,5);
console.log('PASS F10 repeated save, descending selection, merged banks, map isolation, reopen');

// An explicitly empty intro is valid. Missing and malformed counts are not.
const intro={map:'Mission',format:'12',Ready:'13',version:'1',stage:'9',Check:'42',count:'0'};
const source={intro};
assert.equal(api.ums_header(source,'intro',9),false);
intro.emptyWorld='1';intro.Ready='8';
assert.equal(api.ums_header(source,'intro',9),true);
delete intro.count;
assert.equal(api.ums_header(source,'intro',9),false);
console.log('PASS explicit empty-world marker and missing count rejection');

api.PlayerGroupCount=()=>1;api.ums_clearBrowsers();api.ums_onMenu(false,true);
assert(paused);click=1;api.ums_onClick(false,true);assert(!paused);
api.PlayerGroupCount=()=>3;api.ums_onMenu(false,true);assert(!paused);
api.UMS_SaveStageWithDescription=()=>{api.ums_clearBrowsers();api.ums_error='bank full'};
click=10;input='Сохранение';api.ums_onClick(false,true);assert.equal(input,'Сохранение');
console.log('PASS solo F10 pause, network browsing and draft retention on write failure');

// A first click only arms the command. No write can touch the teammate's copy.
const personal=fs.readFileSync("mod/Bank.galaxy","utf8").match(/void ums_clearPersonal\([^]*?^}/m)[0]
 .replace('void ums_clearPersonal(int player)','function ums_clearPersonal(player)')
 .replace(/^    (int|string|bool|bank) /gm,'    let ');
const writes=[];
Object.assign(api,{UMSX_ClearParts(){},BankSectionRemove:(b,k)=>delete b[k],BankSave:b=>writes.push(b),ums_caption(){},ums_note:91,DialogControlGetSelectedItem:()=>1});
vm.runInNewContext(personal,api);
api.ums_onMenu(false,true);
assert.equal(input,'Сохранение');
const others=JSON.stringify(api.ums_banks[4]);
click=71;api.ums_onClick(false,true);assert.equal(writes.length,0);
Object.assign(api,{ums_tab:[],ums_showReport(){}});
click=9;api.ums_onClick(false,true);assert(!api.ums_confirmClear[1]);
click=71;api.ums_onClick(false,true);assert.equal(writes.length,0);
click=1;api.ums_onClick(false,true);assert(!api.ums_confirmClear[1]);
api.ums_onMenu(false,true);click=71;api.ums_onClick(false,true);api.ums_onClick(false,true);
assert.equal(writes.length,2);
assert.equal(JSON.stringify(api.ums_banks[4]),others);
for(const i of [1,17]){
 assert(!Object.keys(api.ums_banks[i]).some(k=>k.startsWith('Mission_V12_1_S')));
 assert(Object.keys(api.ums_banks[i]).some(k=>k.startsWith('Other_V12_1_S')));
}
assert('SYSTEM' in api.ums_banks[1]);
console.log('PASS cancel and confirm personal clearing, other players and map names preserved');

let reason='Unsafe active handler #33',ticks=0,mode='clear',failed='',notices=[];
Object.assign(api,{
 ums_pending:false,ums_visible:false,ums_allowed:true,ums_busy:false,ums_lead:1,ums_broken:false,
 c_timeReal:1,ums_waitReady:()=>false,DataTableGetString:()=>reason,
 DataTableSetString:(_,k,v)=>reason=v,ums_msg:t=>notices.push(t),ums_fail:t=>failed=t,
 StringFind:(s,n)=>s.indexOf(n)+1,
 Wait:(dt,clock)=>{assert(!paused); assert.equal(dt,.0625);assert.equal(clock,1);ticks++;if(mode==='cancel') api.ums_requestSerial++},
 ums_fire:n=>{assert.equal(n,23);if(ticks<7 || (mode==='deferred' && ticks<600)) reason='Unsafe handler custom'}
});
paused=true;
assert(api.ums_waitForManualSave(1));assert.equal(ticks,7);
assert.equal(notices.length,1);
mode='cancel';reason='Active dynamic handler custom';ticks=0;
assert(!api.ums_waitForManualSave(1));assert.equal(ticks,1);
mode='deferred';ticks=0;assert(api.ums_waitForManualSave(1));assert.equal(ticks,600);
reason='Missing unit';ticks=0;assert(!api.ums_waitForManualSave(1));assert.equal(ticks,0);
console.log("PASS manual save at next safe cut, menu cancellation, continued waiting beyond 30 seconds and missing-reference refusal");

// A majority is insufficient even if the initiator is not the host.
const humans=new Set([1,4,9,15]);
let lastVote=true,teamTicks=0;
Object.assign(api,{
 ums_allowed:true,ums_visible:false,ums_pending:false,ums_busy:false,ums_broken:false,
 ums_users:humans,ums_human:p=>humans.has(p),PlayerGroupCount:g=>g.size,
 PlayerGroupHasPlayer:(g,p)=>g.has(p),PlayerGroupAll:()=>humans,
 ums_choose:()=>true,ums_snapshotId:()=>"1:2",ums_approvedSnapshot:"",ums_get:()=>"Night",ums_preview:()=>1,BankValueGetAsString:()=> 'Night',ums_msg(){},
 Wait(){
   teamTicks++;
   api.ums_answer(1,true);api.ums_answer(9,true);
   assert.equal(api.ums_yes,3);
   if(lastVote!==null) api.ums_answer(15,lastVote);
 }
});
for(const stage of [0,5]){
 for(lastVote of [true,false,null]){
   teamTicks=0;
   assert.equal(api.ums_consent(4,stage,'Night'),lastVote===true);
   assert.equal(teamTicks,lastVote===null?120:1);
   assert(!api.ums_ballot);
 }
}
// Bind the actual request path to the exact candidate approved by the voters.
const requestCode=part("string ums_snapshotId(","void UMS_LoadStage(")
 .replace(/^(string|void) (\w+)\(([^)]*)\) \{/gm,(_,t,n,p)=>'function '+n+'('+p.replace(/\w+ (\w+)/g,'$1')+') {')
 .replace(/^    (int|string|text|bool) /gm,'    let ');
vm.runInNewContext(requestCode,api);
let applied=0;
const record={stage:'5',title:'Night',rev:'7',stamp:'11',Check:'42'};
Object.assign(api,{ums_get:key=>record[key],ums_step(){},ums_endStep(){},ums_profileTimer:1,
 TimerGetElapsed:()=>0,ums_changed:false,ums_fallbacks:0,ums_decide:()=>applied++,ums_num:String});
lastVote=true;
assert(api.ums_consent(4,5,""));
record.Check='43';
api.ums_request(5,false,0);
assert.equal(applied,0);
assert.match(failed,/changed/);
assert.equal(api.ums_approvedSnapshot,"");
assert(api.ums_consent(4,5,""));
api.ums_request(5,false,0);
assert.equal(applied,1);
api.ums_choose=()=>false;
assert(!api.ums_consent(4,5,""));
console.log("PASS changed fallback requires another vote and verified candidate");
humans.clear();humans.add(4);teamTicks=0;
assert(api.ums_consent(4,0,'Solo'));assert.equal(teamTicks,0);
assert(!bank.includes('ums_consent('));
console.log('PASS four-player save and load require 4/4, solo bypass, scripted bank independent');
