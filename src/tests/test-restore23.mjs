import {trackedSource} from "./tracked-source.mjs";
import {validateRows} from './bank-fixture.mjs';
// Execute the library functions with deterministic stand-ins for SC2 natives.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const store={}, registry={}, actions=[];
const api={c_triggerControlTypeEditBox:7,GameGetMissionTime:()=>0,UMSX_WriteoutTime:()=>api.GameGetMissionTime(),DataTableGetFixed:(_,k)=>registry[k]??0,uxHeld:false,uxLayoutPending:false,uxLayoutCount:0,uxLayoutNames:[],uxLayoutIds:[],uxLayoutPlayers:[],UMSX_Layout(){},ums_costPass:1,UMSX_Command:()=>true, UMSX_TimerPaused:t=>api.TimerIsPaused(t), UMSX_SetTimerPause:(t,b)=>api.TimerPause(t,b),
 c_maxPlayers:3,UMS_IsLoading:()=>false,uxN:0,uxKey:[],uxValue:[],uxSkipped:0,uxReplayed:0,
 IntToString:String,GameGetSpeedValue:()=>2,GameGetSpeedValueMinimum:()=>0,c_gameSpeedFaster:4,
 PlayerGroupHasPlayer:(pg,p)=>pg.includes(p),DataTableSetFixed:(_,key,x)=>registry[key]=x,
 DialogControlFadeTransparency:(id,pg,time,target)=>{assert(id>0);actions.push([id,target])},
 UMS_SaveInt:(k,v)=>store[k]=v,UMS_SaveString:(k,v)=>store[k]=v,UMS_LoadInt:k=>store[k]??0,
 UMS_LoadString:k=>store[k]??'',ums_num:String,ums_get:k=>store[k]??'',ums_put:(k,v)=>store[k]=v,
 ums_int:k=>Number(store[k]??0),ums_number:Number,ums_fix:String,ums_real:Number,
 StringWord:(s,j)=>s.trim().split(' ')[j-1]??'',ums_i:(s,j)=>Number(s.split(' ')[j-1]),
 ums_f:(s,j)=>Number(s.split(' ')[j-1]),ums_bit:p=>p?'1':'0',StringFind:(s,v)=>s.indexOf(v)+1,
 DataTableValueExists:(_,k)=>k in registry,DataTableSetString:(_,k,v)=>registry[k]=v,
 DataTableGetString:(_,k)=>registry[k],CatalogEntryScope:()=>1,ums_sessionKey:String,
 CatalogFieldIsArray:()=>true,CatalogFieldExists:()=>true,c_gameCatalogAbil:1,CatalogFieldValueCount:()=>3,
 CatalogFieldValueGet:(_,id,path)=>path.includes('Cooldown')?(path.includes('[1]')?'long':'short'):'charge',
 ums_precision:2,ums_missing:0,ums_issued:0,ums_orders:0,ums_retries:0,
 c_orderQueueReplace:0,c_orderQueueAddToEnd:1,c_unitQueuePropertyUsed:2,
 c_orderTargetNone:0,c_orderTargetPoint:1,c_orderTargetUnit:2,c_orderTargetItem:3,
 UnitAbilityExists:()=>true,UnitQueueGetProperty:()=>0,AbilityCommand:(id,index)=>[id,index],
 OrderTargetingUnit:(cmd,target)=>[cmd,target],OrderTargetingItem:(cmd,target)=>[cmd,target],
 OrderTargetingPoint:(cmd,target)=>[cmd,target],Order:cmd=>[cmd],ums_ref:i=>i===8?84:null,
 ums_pt:(s,j)=>s.split(' ').slice(j-1).map(Number),UnitOrderIsValid:(u,o)=>o[0][0]!=='forbidden',
 UnitIssueOrder:(u,o,mode)=>{actions.push([o,mode]);return true},ums_unitField:()=>String(12)
};
function load(file,...names){
 const src=file==='Tracked' ? trackedSource : fs.readFileSync((['LibraryLayout','ForgetControl','GraphControl49','RegisteredList50'].includes(file)?'ums_scenario/galaxy/':'mod/')+file+'.galaxy','utf8');
 runFunctions(src,names);
}
function runFunctions(src,names){
 for(const name of names){
  const raw=src.match(new RegExp('^\\w+ '+name+'\\([^]*?^}', 'm'))[0];
  const fn=raw.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')')
     .replace(/^(\s*)string (\w+);$/gm,'$1let $2="";')
     .replace(/^(\s*)(int|fixed|bool|point|order|unit|unitgroup|abilcmd|string|timer|playergroup) /gm,'$1let ');
  vm.runInNewContext(fn,api);
 }
}
load('Tracked','UMSX_MarkFade','UMSX_FadeValue','UMSX_FadeIO','UMSX_HoldControl','UMSX_Fade','UMSX_Observe','UMSX_SavePresentation','UMSX_LoadPresentation');
api.UMSX_Fade(0,[1],1,100);
api.UMSX_Fade(12,[1,2],1,0);
assert.deepEqual(actions,[[12,0]]);
assert.equal(api.uxSkipped,1);
assert.equal(registry['UMS.fade.12.2'],0);
console.log('PASS missing difficulty label does not call native, next control still fades');
for(const [k,v] of [['region','red'],['all','hidden'],['region','blue']])api.UMSX_Observe(k,v);
api.UMSX_SavePresentation();
for(let i=0;i<20;i++){
 api.UMSX_Observe('later','destroy');
 assert.equal(api.UMSX_LoadPresentation(),2);
 assert.deepEqual(api.uxValue.slice(0,2),['hidden','blue']);
}
console.log('PASS overlapping visual transforms compacted in order and rewound 20 times');
load('Tracked','UMSX_TargetKind');
Object.assign(api,{UnitOrderCount:()=>0,ums_orderMatches:0,ums_unverified:0,ums_castEstimates:0,ums_timedEffects:0});
load('Advanced','ums_links','ums_orderColumn','ums_matchingOrders','ums_commands');
assert.equal(api.ums_links('Blink',3),'short charge long charge ');
api.CatalogFieldValueGet=()=>{throw new Error('cache miss')};
assert.equal(api.ums_links('Blink',3),'short charge long charge ');
console.log('PASS multiple cost rows, deduplication and player cache');
for(let i=1;i<=8;i++)store['o1_'+i]='move 0 1 '+i+' 1';
store.o1_9='Repair 0 2 8'; store.o1_10='Item 0 3 8';store.o1_11='Item 0 3 9';store.o1_12='forbidden 0 0';
for(let n=0;n<20;n++){
 actions.length=0; api.ums_commands(2,'1');
 assert.equal(actions.length,10);
 assert.equal(actions[0][1],0);
 assert(actions.slice(1).every(x=>x[1]===1));
 assert.equal(actions[9][0][1],84);
}
assert.equal(api.ums_missing,20);
console.log('PASS 10 orders per restore, item and unit relink, missing and invalid targets skipped');

// Checkpoint during the restored first interval. The later save must not cancel rearming.
let creates=0, remaining=17, duration=60, paused=false;
const t={}, starts=[];
Object.assign(api,{
 uxCount:0,uxExpiredCount:0,uxExpired:[],uxDormantCount:0,uxDormant:[],uxIdlePaused:[],uxRestoredSlice:[],TimerGetElapsed:()=>duration-remaining,uxTimers:[],uxLoop:[],uxPeriod:[],uxClock:[],ums_reg:1,ums_epoch:2,
 ums_rearmVersion:[0],ums_expiry:[],ums_kind:['timer'],ums_timers:[],ums_privateClock:[],ums_armed:[],ums_periodic:[],ums_period:[],
 ums_timerCount:0,ums_timerOK:0,ums_clockType:[],c_timeReal:1,
 ums_register:()=>0,UMS_SaveReal:api.UMS_SaveInt,UMS_SaveBool:api.UMS_SaveInt,
 UMS_LoadReal:api.UMS_LoadInt,UMS_LoadBool:api.UMS_LoadInt,TimerIsPaused:()=>paused,
 TimerGetRemaining:()=>remaining,TimerGetDuration:()=>duration,EventTimer:()=>t,
 TimerStart:(_,d,loop,clock)=>{duration=d;remaining=d;starts.push([d,loop,clock]);},
 TimerPause:(_,value)=>paused=value,TriggerCreate:()=>++creates,TriggerEnable:(_,on)=>api.watcher=on,TriggerAddEventTimer(){},
 TriggerDestroy(){throw Error('repeated registration lost the original callback')},Wait(){}
});
load('Registry','UMS_RegisterTimerEx','ums_timeIO','ums_expire');
load('Tracked','UMSX_TimerIndex','UMSX_Dormant','UMSX_ClearExpired','UMSX_Expired','UMSX_ParkExpired','UMSX_MatchesEndpoint','UMSX_EndpointPaused','UMSX_TimerGetRemaining','UMSX_TimerIsPaused','UMSX_TimerPause','UMSX_CancelInterval','UMSX_RestoreInterval','UMSX_TimerGetElapsed','UMSX_TimerGetDuration','UMSX_Start','UMSX_Timer','UMSX_Restart');
for(const name of ["reg","kind","timers","rearmVersion","armed","expiry"]){
 Object.defineProperty(api,"libA55E0401_gv_ums_"+name,{get:()=>api["ums_"+name]});
}
api.UMSX_Start(t,60,true,0);
remaining=17;
api.UMSX_Timer('wave',t,true); api.ums_timeIO(0,'timer_wave',true);
assert.equal(api.watcher,false);
for(let pass=0;pass<20;pass++){
 api.UMSX_Timer('wave',t,false); api.ums_timeIO(0,'timer_wave',false);
 assert.equal(remaining,17);
 assert.equal(api.watcher,true);
 assert.equal(api.UMSX_TimerGetElapsed(t),43);
 assert.equal(api.UMSX_TimerGetDuration(t),60);
 remaining=12;
 assert.equal(api.UMSX_TimerGetElapsed(t),48);
 remaining=17;
 api.UMSX_Timer('wave',t,true);
 remaining=0;
 api.ums_expire(false,true);api.ums_expire(false,true);
 assert.equal(api.watcher,false);
 assert.equal(api.UMSX_TimerGetDuration(t),60);
 assert.equal(api.UMSX_TimerGetElapsed(t),0);
 assert.deepEqual(starts.slice(-2),[[17,false,0],[60,true,0]]);
}
assert.equal(creates,1);assert.equal(starts.length,41);assert.equal(api.ums_timerOK,20);
console.log('PASS timer save after restore, 17 s then 60 s without duplicate callbacks x20');
// Replace the restored first interval before it expires or while the rearm
// observer is yielded. A consumed replacement must not revive the old period.
for(const duringWait of [false,true]){
 api.UMSX_Timer("wave",t,false);
 api.ums_timeIO(0,"timer_wave",false);
 assert.equal(api.watcher,true);
 const replace=()=>{api.UMSX_Start(t,2,false,0);remaining=0;};
 const before=starts.length;
 if(duringWait){remaining=0;api.Wait=replace;}
 else replace();
 api.ums_expire(false,true);
 api.Wait=()=>{};
 assert.deepEqual(starts.slice(before),[[2,false,0]]);
 assert.equal(api.watcher,false);
}
api.UMSX_Timer("wave",t,false);
api.ums_timeIO(0,"timer_wave",false);
api.UMSX_Restart(t);
assert.equal(api.watcher,false);
console.log("PASS explicit starts and restarts cancel future and yielded periodic rearming");

// The initial charge and cooldown can both be zero. Delta application must be idempotent.
const costs=[0,0,0,0,0,0];
Object.assign(api,{ums_sharedCost(){},UnitGetOwner:()=>1,ums_abilities:0,ums_verified:0});
for(const [i,name] of ['AbilityGetCooldown','GetCooldown','AbilityGetChargeUsed','GetChargeUsed','AbilityGetChargeRegen','AbilityGetChargeRegenFull'].entries()){
 api['Unit'+name]=()=>costs[i];
 api['Unit'+name.replace('Get','Add').replace(/Regen$/,'RegenRemaining')]=(...args)=>{costs[i]+=args.at(-1)};
}
load('Advanced','ums_pair');
for(const [id,expected] of [['zero',[0,0,0,0,0,0]],['reload',[10,12,2,3,7.5,2]]]){
 costs.splice(0,6,...expected);
 api.ums_pair(1,'Blink',id,'shared','charge',1,true);
 costs.fill(8);
 for(let pass=0;pass<20;pass++)api.ums_pair(1,'Blink',id,'shared','charge',1,false);
 assert.deepEqual(costs,expected);
}
assert.equal(api.ums_verified,40);
console.log('PASS charges, cooldown and regeneration differences including zero x20');

// Keep both production slots intact on a second load. Verify progress and pause separately.
const slots=[['Marine'],['Tank']],progress=[98,99],hold=[false,true];
let issued=0,cancels=0;
Object.assign(store,{jobs2:'2',q2_0:'Ghost ',q2_1:'Upgrade ',job2_1:'Train 0',job2_2:'Research 1',
 progress2_0:'12',progress2_1:'37',qp2_0:'1',qp2_1:'0'});
Object.assign(api,{c_unitQueuePropertyTotal:3,c_unitProgressStageCancel:4,c_unitProgressStagePause:5,
 c_unitProgressStageResume:6,c_unitProgressStatePaused:7,FixedToInt:Math.trunc,
 UnitQueueGetProperty:()=>2,UnitQueueItemCount:(_,s)=>slots[s].length,UnitQueueItemGet:(_,i,s)=>slots[s][i-1],
 UnitCheckProgressState:(_,s)=>hold[s],UnitGetProgressComplete:(_,s)=>progress[s],
 UnitSetProgressComplete:(_,s,v)=>progress[s]=v,
 UnitSetProgressStage:(_,s,v)=>{if(v===4){slots[s].shift();cancels++}else hold[s]=v===5},
 UnitIssueOrder:(_,[[id,s]])=>{issued++;slots[s].push(id==='Train'?'Ghost':'Upgrade');return true},
 ums_factory:()=>true,ums_rallies(){},ums_jobs:0,ums_jobMatches:0,ums_attempted:0,ums_unverified:0});
load('Advanced','ums_queue','ums_queueTimes','ums_factoryLoad');
api.ums_precision=0; api.ums_factoryLoad(2,'2'); assert.equal(cancels,0);
api.ums_precision=2;
for(let pass=0;pass<20;pass++)api.ums_factoryLoad(2,'2');
assert.equal(cancels,2); assert.equal(issued,2); assert.equal(api.ums_jobMatches,40);
assert.deepEqual(progress,[12,37]); assert.deepEqual(hold,[true,false]);
console.log('PASS two changed production slots, progress and pause, no duplicate jobs x20');

// Restore a reused structure with an extra effect and a missing stack.
const effects={Shield:1,Late:2};
let combat=0,applied=0;
Object.assign(api,{
 UMSX_UnitVisualIO(){},UMSX_AnimationIO(){},UMSX_RestorePause(){},ums_record:()=>Array(26).fill('0').join(' '),ums_unitField:()=>1,ums_buffRecord:()=> 'Shield 2 8 11 1 1',
 ums_dest:[0,1,2],ums_extras:0,ums_buffs:0,ums_buffOK:0,ums_cdCount:0,ums_waveFlags(){},ums_behaviorCosts(){},
 ums_restoreCombat:()=>combat++,ums_costs(){},UnitBehaviorCountAll:()=>Object.keys(effects).length,
 UnitBehaviorGet:(_,i)=>Object.keys(effects)[i-1],UnitBehaviorCount:(_,k)=>effects[k]??0,
 UnitBehaviorAdd:(_,k,c,n)=>{assert.equal(c,84);effects[k]+=n;applied+=n},
 UnitBehaviorRemove:(_,k,n)=>{effects[k]-=n;if(!effects[k])delete effects[k]},
 UnitBehaviorSetDurationRemaining:(_,k,d)=>assert.equal(d,11),UnitBehaviorEnabled:()=>true,
 UnitBehaviorEffectUnit:()=>84,UnitTestState:()=>false,UnitSetPropertyFixed(){},UnitGetPropertyFixed:()=>0
});
for(const token of fs.readFileSync('mod/World.galaxy','utf8').matchAll(/\bc_(?:unitProp|unitState|effectUnit)\w+/g))api[token[0]]=0;
api.UnitBehaviorEffectPlayer=()=>1;api.UnitBehaviorDuration=()=>11;
load('World','ums_saveStackSources','ums_stacks','ums_restoreUnit','ums_checkBuffs');
for(let pass=0;pass<20;pass++){api.ums_restoreUnit(8);api.ums_checkBuffs(84,'8')}
assert.deepEqual(effects,{Shield:2}); assert.equal(applied,1); assert.equal(api.ums_buffOK,20);
const sources=[84,98,84],casters={84:8,98:9};
const stacks={...api,ums_uid:u=>casters[u],ums_ref:i=>i===8?84:98,
 UnitBehaviorCount:()=>sources.length,UnitBehaviorEffectUnit:(_u,_b,_c,i)=>sources[i],
 UnitBehaviorEffectPlayer:(_u,_b,_c,i)=>sources[i]===84?1:2,
 UnitBehaviorAdd:(_u,_b,caster)=>sources.push(caster),UnitBehaviorRemove:(_u,_b,n)=>sources.splice(-n)};
vm.runInNewContext(api.ums_saveStackSources.toString()+'\n'+api.ums_stacks.toString(),stacks);
stacks.ums_saveStackSources(1,'8_1','Poison',3);
assert.equal(store.st8_1,'1 9 2 ');
for(let step=0;step<20;step++){
 sources.splice(0,3,98,98,84);
 assert.equal(stacks.ums_stacks(1,'Poison 3 8 10 1 1',store.st8_1,false),false);
 assert(stacks.ums_stacks(1,'Poison 3 8 10 1 1',store.st8_1,true));
 assert.deepEqual(sources,[84,98,84]);
 assert(stacks.ums_stacks(1,'Poison 3 8 10 1 1',store.st8_1,false));
}
console.log("PASS mixed stack casters and changed prefix x20");
assert.equal(api.ums_extras,1); assert.equal(combat,20);
console.log('PASS post-save buff removed, caster restored, structure combat pass x20');

// Rebuilt controls receive new IDs. List content follows the saved player, not the live ID.
const lists={};api.uxUnknown=0;
const list=(id,p)=>lists[id+'.'+p]??=[];
Object.assign(api,{
 c_triggerControlTypeSlider:8,c_triggerControlTypeProgressBar:9,c_triggerControlTypeCheckBox:6,c_triggerControlTypeUnitModel:10,
 c_triggerControlTypeImage:5,c_triggerControlTypeButton:1,c_triggerControlTypeLabel:2,c_triggerControlTypeListBox:3,c_triggerControlTypePulldown:4,
 c_playerTypeUser:1,c_playerStatusActive:1,PlayerType:()=>1,PlayerStatus:()=>1,PlayerGroupSingle:q=>[q],
 UMS_GetMappedPlayer:p=>3-p,DialogControlGetType:()=>3,
 UMS_SaveText:api.UMS_SaveString,UMS_LoadText:api.UMS_LoadString,
 libA55E0401_gv_ums_src:1,libA55E0401_gv_ums_sec:"live",
 UMSX_TotalKeyCount:()=>Object.keys(store).length,UMSX_BankKeyExists:(_,s,k)=>k.startsWith("NameT") ? Object.hasOwn(store,k.slice(5)) : /^[ISBCF]/.test(k) && Object.hasOwn(store,k.slice(1)),
 DataTableSetText:api.DataTableSetString,DataTableGetText:api.DataTableGetString,
 DataTableSetInt:api.DataTableSetString,DataTableGetInt:api.DataTableGetString,DataTableGetFixed:api.DataTableGetString,
 DialogControlRemoveAllItems:(id,pg)=>pg.forEach(p=>list(id,p).length=0),
 DialogControlAddItem:(id,pg,x)=>pg.forEach(p=>list(id,p).push(x)),
 DialogControlRemoveItem:(id,pg,index)=>pg.forEach(p=>list(id,p).splice(index-1,1)),
 DialogControlGetItemCount:(id,p)=>list(id,p).length
});
const observedProps=[...new Set(trackedSource.match(/c_triggerControlProperty\w+/g))];
observedProps.forEach((name,i)=>api[name]=1000+i);
load('Tracked',...['Bool','Color','String','Text','Int','Fixed'].map(type=>'UMSX_Observe'+type));
const mirror={};
registry["UMS.VerifyError"]="";
Object.assign(api,{
 DialogControlGetSelectedItem:(id,p)=>mirror[id+"selected"+p]??(p===2 && list(id,p).length?1:0),
 DialogControlSelectItem:(id,g,v)=>mirror[id+'selected'+g]=v,
 DialogControlClearSelectedItem:(id,g)=>mirror[id+'selected'+g]=0,
 DialogControlIsEnabled:(id,p)=>mirror[id+'enabled'+p]??true,
 DialogControlIsVisible:(id,p)=>mirror[id+'visible'+p]??true,
 DialogControlSetVisible:(id,pg,v)=>pg.forEach(p=>mirror[id+'visible'+p]=v),
 DialogControlSetEnabled:(id,pg,v)=>pg.forEach(p=>mirror[id+'enabled'+p]=v),
 DataTableSetBool:api.DataTableSetString,DataTableGetBool:api.DataTableGetString
});
load('Tracked','UMSX_FadePayload','UMSX_ControlPayload','UMSX_ApplyRange','UMSX_Properties','UMSX_UIFlags','UMSX_ApplyFlags','UMSX_StandardControl','UMSX_Mismatch',
 'UMSX_DialogControlSetVisible','UMSX_DialogControlSetEnabled');
load('Tracked','UMSX_ListKey','UMSX_CheckListPrefix','UMSX_RemoveAllItems','UMSX_AddItem','UMSX_RemoveItem','UMSX_Appearance','UMSX_State','UMSX_SeatFlags','UMSX_DeferLayout','UMSX_ListValid','UMSX_ListPayload','UMSX_ApplyListRows','UMSX_ListRows','UMSX_Control');
// An external row followed by an observed removal can return the list to
// the old length. Length equality alone cannot recover the missing labels.
{
 const id=420, key=api.UMSX_ListKey(id,1);
 for(let i=0;i<100;i++){
  api.UMSX_RemoveAllItems(id,[1,2]);
  api.UMSX_AddItem(id,[1,2],"A");
  api.UMSX_AddItem(id,[1,2],"B");
  api.DialogControlAddItem(id,[1],"outside");
  api.UMSX_RemoveItem(id,[1],1);
  assert.deepEqual(list(id,1),["B","outside"]);
  assert.notEqual(registry[key],2,"stale mirror accepted after a hidden append");
  assert.equal(registry[api.UMSX_ListKey(id,2)],2);
  api.UMSX_RemoveAllItems(id,[1]);
  api.UMSX_AddItem(id,[1],"A");
  api.UMSX_AddItem(id,[1],"B");
  api.UMSX_AddItem(id,[1],"C");
  api.DialogControlRemoveItem(id,[1],1);
  api.UMSX_AddItem(id,[1],"outside");
  assert.notEqual(registry[key],3,"stale mirror accepted after a hidden removal");
  api.UMSX_RemoveAllItems(id,[1]);
  for(const text of ["A","B","C"])api.UMSX_AddItem(id,[1],text);
  delete registry[key+"2"];
  api.UMSX_RemoveItem(id,[1],1);
  assert.notEqual(registry[key],2,"missing label was turned into an empty row");
  api.UMSX_RemoveAllItems(id,[1]);
  api.UMSX_AddItem(id,[1],"");
  api.UMSX_AddItem(id,[1],"A");
  api.UMSX_RemoveItem(id,[1],2);
  assert.equal(registry[key],1);
  assert.equal(registry[key+"1"],"");
  api.UMSX_ListRows("Mirror",id,1,[1],true);
  api.UMSX_AddItem(id,[1],"B");
  api.UMSX_ListRows("Mirror",id,1,[1],false);
  assert.deepEqual(list(id,1),[""]);
 }
 console.log("PASS list mirror gaps, independent seats and empty labels x100");
}
// The real bank distinguishes a B marker from an F target even at zero.
const boolKey=k=>k.endsWith('F')?'B'+k:k;
api.UMS_SaveBool=(k,v)=>store[boolKey(k)]=v;
api.UMS_LoadBool=k=>store[boolKey(k)]??false;
api.UMSX_AddItem(53,[1,2],'line A');api.UMSX_AddItem(53,[2],'line B');
api.UMSX_RemoveItem(53,[2],1);api.UMSX_Fade(53,[2],0.5,35);
api.UMSX_Control('List',53,true);
{
 const apply=api.UMSX_ApplyFlags;
 let writes=0;
 api.UMSX_ApplyFlags=(...args)=>{writes++;apply(...args)};
 for(const key of ['BListu2F','Listu2F','Listu2left','Listu2now']){
  const value=store[key];
  assert.notEqual(value,undefined);
  delete store[key];
  api.UMSX_Control('List',94,false);
  assert.match(registry['UMS.VerifyError'],/Invalid control fade List P2/);
  assert.equal(writes,0);
  registry['UMS.VerifyError']='';
  store[key]=value;
 }
 for(const time of [-1,0]){
  store.Listu2left=time;
  assert.equal(api.UMSX_FadePayload('Listu2',false),false);
 }
 store.Listu2left=0.5;
 assert.equal(store.Listu2now,0);
 store.BopaqueF=true;
 store.opaqueF=0;
 assert.equal(api.UMSX_FadePayload('opaque',false),true);
 assert.equal(api.UMSX_FadePayload('opaque',true),false);
 api.UMSX_ApplyFlags=apply;
 console.log('PASS typed fade preflight rejects damaged second player before flags and preserves zero samples and settled targets');
}
for(let pass=0;pass<20;pass++){
 api.UMSX_AddItem(94,[1,2],'newer');
 api.UMSX_Control('List',94,false);
 assert.deepEqual(list(94,1),['line B']);assert.deepEqual(list(94,2),['line A']);
 assert.equal(registry['UMS.fade.94.1'],35);
}
console.log('PASS two viewers, list deletion and fade restored on a new control after seat swap x20');

// A choice list can be empty for just one seat. The cached labels from
// before a clear must not become visible when restoring into another ID.
{
 const key='DelayedRows';
 const enter=id=>{
  api.UMSX_AddItem(id,[1,2],'shared');
  api.UMSX_AddItem(id,[2],'localized');
  api.UMSX_RemoveAllItems(id,[1]);
  api.DialogControlClearSelectedItem(id,[1]);
  api.DialogControlSelectItem(id,[2],2);
 };
 enter(803);
 api.UMSX_Control(key,803,true);
 assert.equal(store[key+'u1ObservedRows48'],1);
 assert.equal(store[key+'u2ObservedRows48'],3);
 for(let pass=0;pass<100;pass++){
  const id=900+pass;
  api.UMSX_AddItem(id,[1,2],'future');
  api.UMSX_Control(key,id,false);
  assert.deepEqual(list(id,1),['shared','localized']);
  assert.deepEqual(list(id,2),[]);
  assert.equal(api.DialogControlGetSelectedItem(id,1),2);
  assert.equal(api.DialogControlGetSelectedItem(id,2),0);
  api.UMSX_RemoveAllItems(id,[1,2]);
  enter(id);
  assert.deepEqual(list(id,2),['shared','localized']);
  assert.deepEqual(list(id,1),[]);
 }
 assert.equal(registry['UMS.VerifyError'],'');
 console.log('PASS delayed per-seat clear, empty selection, new ID and continued insertion x100');
}
// Exercise the generated preflight and final readback against the mod's
// row codec. Geometry here is a fixture for the separate position verifier.
{
 load('GraphControl49','UMSF49_CheckJournal','UMSF49_FadeMatches','UMSF50_SeatProperties','UMSF49_SeatRecord','UMSF49_Registered',
      'UMSF50_MeterRange','UMSF49_GraphControl','UMSF49_Built');
 const getParent=api.DialogControlGetDialog;
 const resize=api.UMSX_DialogControlSetSize;
 api.UMSX_DialogControlSetSize=(id,pg,w,h)=>assert.deepEqual([id,w,h],[72,100,60]);
 api.DialogControlGetDialog=()=>100;
 const key='Choice';
 api.UMSX_AddItem(71,[1,2],'first');
 api.UMSX_AddItem(71,[1,2],'second');
 api.DialogControlSelectItem(71,[1],2);
 api.DialogControlClearSelectedItem(71,[2]);
 load('RegisteredList50','UMSF50_ListCapture');
 registry['UMS.Block']='';
 api.UMSF50_ListCapture(key,71,3);
 assert.equal(registry['UMS.Block'],'');
 const missingLabel=api.UMSX_ListKey(71,2)+'2';
 const savedLabel=registry[missingLabel];
 delete registry[missingLabel];
 api.UMSF50_ListCapture(key,71,3);
 assert.match(registry['UMS.Block'],/Missing list label Choice P2 #2/);
 registry[missingLabel]=savedLabel;
 registry['UMS.Block']='';
 api.UMSX_Control(key,71,true);
 store.ChoiceSlot47=2;
 store.ChoiceUILive=true;
 for(const p of [1,2]) {
  const seat=key+'u'+p;
  store[seat+'full']=1;
  store[seat+'HasW']=true;
  store[seat+'W']=100;
  store[seat+'H']=60;
  store[seat+'pos']='0 0 0';
 }
 const check=before=>api.UMSF49_Registered(key,before?0:72,before?0:100,3,before);
 const built=before=>api.UMSF49_Built(key,before?0:72,before?0:100,3,before,false);
 assert(!built(true),'missing child marker');
 store.ChoiceChild=1;
 assert(built(true));
 assert(!built(false),'a future list must disappear');
 store.ChoiceChild=2;
 assert(built(true),registry['UMS.Block']);
 // A pre-start checkpoint has no list. A later one has per-seat rows
 // and a different engine handle after recreation. Test both directions.
 runFunctions(fs.readFileSync('ums_scenario/galaxy/JournalList50.galaxy','utf8'),['UMSF50_JournalList']);
 api.c_invalidDialogId=-1;
 api.c_invalidDialogControlId=-1;
 let captured=0,readback=0;
 api.UMSX_StockPosition47=id=>{assert.equal(id,71);captured++};
 api.UMSX_CheckStock47=(name,id)=>{assert.equal(name,key);assert.equal(id,72);readback++};
 const journal=(phase,parent,child)=>api.UMSF50_JournalList("Owner",key,parent,child,3,phase);
 for(let pass=0;pass<100;pass++){
  store.OwnerLife=1;store.OwnerLive=false;
  assert(journal(0,-1,-1));
  assert(journal(1,100,72));
  assert(!journal(2,100,72),"a hidden future window must be retired");
  assert(journal(2,-1,-1));
  registry['UMS.VerifyError']='';
  store.OwnerLife=2;store.OwnerLive=true;
  assert(journal(0,100,71));
  assert(journal(1,-1,-1));
  assert(!journal(2,101,72),"unexpected parent accepted");
  registry['UMS.VerifyError']='';
  api.UMSX_AddItem(72,[1,2],'later');
  api.UMSX_Control(key,72,false);
  assert(journal(2,100,72),registry['UMS.VerifyError']);
  assert.deepEqual(list(72,1),['first','second']);
  assert.equal(api.DialogControlGetSelectedItem(72,2),2);
  store.OwnerLife=1;
  assert(!journal(1,100,72),"inconsistent lifetime accepted");
  registry["UMS.Block"]='';
 }
 assert.equal(captured,100);
 assert.equal(readback,100);
 console.log('PASS journal list before startup, remapped seats, parent rejection and 100 rewinds');
 runFunctions(fs.readFileSync('ums_scenario/galaxy/PersistentChild50.galaxy','utf8'),
    ['UMSF50_PersistentChild']);
 const previousType=api.DialogControlGetType;
 for (const kind of [api.c_triggerControlTypeListBox,api.c_triggerControlTypePulldown]) {
  api.DialogControlGetType=()=>kind;
  api.UMSX_Control(key,71,true);
  const slot=(phase,id=72,parent=100)=>api.UMSF50_PersistentChild(key,id,parent,kind,phase);
  assert(slot(0,71));
  assert.equal(registry['UMS.Block'],'');
  delete registry[missingLabel];
  slot(0,71);
  assert.match(registry['UMS.Block'],/Missing list label/);
  registry[missingLabel]=savedLabel;
  registry['UMS.Block']='';
  assert(!slot(1,72,101));
  registry['UMS.Block']='';
  for(let pass=0;pass<100;pass++){
   api.UMSX_AddItem(72,[1,2],'future');
   assert(slot(1),registry['UMS.Block']);
   api.UMSX_Control(key,72,false);
   assert(slot(2),registry['UMS.VerifyError']);
   assert.deepEqual(list(72,2),['first','second']);
   assert.equal(api.DialogControlGetSelectedItem(72,2),2);
   api.DialogControlSelectItem(72,[1],2);
   assert(!slot(2));
   assert.match(registry['UMS.VerifyError'],/list selection/);
   registry['UMS.VerifyError']='';
  }
 }
 api.DialogControlGetType=previousType;
 api.UMSX_Control(key,71,true);
 console.log('PASS persistent list and pulldown, sparse labels, swapped seats and continued selection x100');
 const fixed=fs.readFileSync('ums_scenario/galaxy/SharedList50.galaxy','utf8')
  .replaceAll('@key','Choice').replaceAll('@kind','3').replaceAll('@rows','2');
 runFunctions(fixed,['UMSF50_ListChoice']);
 const shared=before=>api.UMSF50_ListChoice(key,before?0:72,before);
 assert(shared(true),registry['UMS.Block']);
 assert(check(true),registry['UMS.Block']);
 for(let pass=0;pass<100;pass++){
  api.UMSX_AddItem(72,[1,2],'later');
  api.UMSX_Control(key,72,false);
  assert(built(false),registry['UMS.VerifyError']);
  assert(shared(false),registry['UMS.VerifyError']);
  assert(check(false),registry['UMS.VerifyError']);
  assert.deepEqual(list(72,1),['first','second']);
  assert.deepEqual(list(72,2),['first','second']);
  assert.equal(api.DialogControlGetSelectedItem(72,1),0);
  assert.equal(api.DialogControlGetSelectedItem(72,2),2);
  api.DialogControlSelectItem(72,[1],2);
  assert(!shared(false));
  assert(!built(false));
  assert(!check(false));
  assert.match(registry['UMS.VerifyError'],/list selection/);
  registry['UMS.VerifyError']='';
 }
 for(const field of ['Seats48','u1ObservedRows48','u2Selected','u2L2']){
  const value=store[key+field];
  assert.notEqual(value,undefined);
  delete store[key+field];
  assert(!shared(true),field);
  assert(!built(true),field);
  assert(!check(true),field);
  assert.match(registry["UMS.Block"],/Control Choice/);
  store[key+field]=value;
  registry['UMS.VerifyError']=registry['UMS.Block']='';
 }
 api.DialogControlGetDialog=getParent;
 api.UMSX_DialogControlSetSize=resize;
 console.log('PASS registered and builder lists x100, mapped selection, missing roster, count, label and selection');
}

// An explicit zero selection differs from a missing bank key.
for(const section of ['live','UMS12_Recovery']){
 api.libA55E0401_gv_ums_sec=section;
 api.UMSX_ListRows('Vote',53,1,[1],true);
 const originalVote=[...list(94,2)];
 for(const count of [0,-1,1,2147483647]){
  store.VoteObservedRows48=count;
  registry['UMS.VerifyError']='';
  api.UMSX_ListRows('Vote',94,2,[2],false);
  assert.match(registry['UMS.VerifyError'],/Incomplete list Vote observed count/);
  assert.deepEqual(list(94,2),originalVote);
 }
 delete store.VoteObservedRows48;
 registry['UMS.VerifyError']='';
 assert.equal(api.UMSX_ListPayload('Vote'),true,'legacy list without count witness');
 assert.equal(api.UMSX_ListPayload('UnseenTemplate'),true,'template without observed labels');
 assert.equal(registry['UMS.VerifyError'],'');
 for(const missing of ['Selected','List','L1']){
  api.UMSX_ListRows('Vote',53,1,[1],true);
  const old=store['Vote'+missing];
  delete store['Vote'+missing];
  registry['UMS.VerifyError']='';
  const before=[...list(94,2)];
  api.UMSX_ListRows('Vote',94,2,[2],false);
  assert.match(registry['UMS.VerifyError'],/Incomplete list Vote/);
  assert.deepEqual(list(94,2),before);
  store['Vote'+missing]=old;
 }
}
registry['UMS.VerifyError']='';
api.libA55E0401_gv_ums_sec='live';
console.log('PASS missing row, selection and count detected before replacing a live vote list');
const normalSelect=api.DialogControlSelectItem;
api.DialogControlSelectItem=()=>{};
mirror["94selected1"]=0;
api.UMSX_Control("List",94,false);
assert.match(registry["UMS.VerifyError"],/Selected item expected 1 got 0/);
registry["UMS.VerifyError"]="";
api.DialogControlSelectItem=normalSelect;
api.UMSX_Control("List",94,false);
store.Listu1Selected=999;
api.UMSX_Control("List",94,false);
assert.match(registry["UMS.VerifyError"],/Invalid selection Listu1/);
store.Listu1Selected=0;
registry["UMS.VerifyError"]="";
load('LibraryLayout','UMSL_GridRow','UMSL_GridInput','UMSL_Grid');
load('Tracked','UMSX_LayoutKey');
Object.assign(api,{StringToInt:Number,c_triggerControlTypeCheckBox:6,c_triggerControlTypeEditBox:7,
 c_triggerControlTypeSlider:8,c_triggerControlTypeProgressBar:9,c_triggerControlTypePanel:10});
const priorSelected=api.DialogControlGetSelectedItem;
api.DialogControlGetSelectedItem=(id,p)=>mirror[id+'selected'+p]??priorSelected(id,p);
api.UMSL_Grid("GridList",53,true);
const gridSelect=api.DialogControlSelectItem,gridClear=api.DialogControlClearSelectedItem;
let selectionWrites=0;
api.DialogControlSelectItem=(...args)=>{selectionWrites++;gridSelect(...args)};
api.DialogControlClearSelectedItem=(...args)=>{selectionWrites++;gridClear(...args)};
for(let pass=0;pass<100;pass++){
 api.UMSX_AddItem(99,[1,2],"future");
 selectionWrites=0;
 api.UMSL_Grid("GridList",99,false);
 assert.equal(selectionWrites,2,"one selection write per mapped player");
 assert.deepEqual(list(99,1),['line B']);
 assert.deepEqual(list(99,2),['line A']);
 assert.equal(mirror["99selected1"],1);
 assert.equal(mirror["99selected2"],0);
 assert.equal(registry["UMS.fade.99.1"],35);
 assert.equal(registry["UMS.VerifyError"],"");
}
// Removing both headers used to look like an unobserved template.
function loseHeaders(prefix,restore){
 const count=store[prefix+"List"],selected=store[prefix+"Selected"];
 assert.ok(count>0);
 assert.notEqual(selected,undefined);
 delete store[prefix+"List"];
 delete store[prefix+"Selected"];
 registry["UMS.VerifyError"]="";
 restore();
 assert.match(registry["UMS.VerifyError"],/Incomplete list/);
 store[prefix+"List"]=count;
 store[prefix+"Selected"]=selected;
 registry["UMS.VerifyError"]="";
}
selectionWrites=0;
loseHeaders("GridListRowsu2",()=>api.UMSL_Grid("GridList",99,false));
assert.equal(selectionWrites,0);
const savedGridInput=store.GridListg2Input;
store.GridListg2Input=0;
selectionWrites=0;
api.UMSL_Grid("GridList",99,false);
assert.match(registry["UMS.VerifyError"],/Conflicting grid selection/);
assert.equal(selectionWrites,0);
store.GridListg2Input=savedGridInput;
registry["UMS.VerifyError"]="";
const gridCount=store.GridListRowsu2Type;
store.GridListRowsu2Type=gridCount+1;
api.UMSL_Grid("GridList",99,false);
assert.match(registry["UMS.VerifyError"],/Control type mismatch/);
assert.equal(selectionWrites,0);
store.GridListRowsu2Type=gridCount;
registry["UMS.VerifyError"]="";
api.DialogControlSelectItem=gridSelect;
api.DialogControlClearSelectedItem=gridClear;
api.DialogControlGetSelectedItem=priorSelected;
console.log("PASS library list labels, selection and fade after handle and player swap x100");

const labels=Array.from({length:4097},(_,i)=>i===211?"":"line"+i);
for(const label of labels)api.UMSX_AddItem(54,[1],label);
api.UMSX_Control("Long",54,true);
const existsBeforeLong=api.UMSX_BankKeyExists;
let scanned=0;
api.UMSX_BankKeyExists=(b,s,k)=>{
 if(k.startsWith("NameTLongu1L"))scanned++;
 return existsBeforeLong(b,s,k);
};
api.UMSX_Control("Long",95,false);
api.UMSX_BankKeyExists=existsBeforeLong;
assert.equal(scanned,labels.length,"one label preflight per Expanded restore");
assert.deepEqual(list(95,2),labels);
list(95,2).push("future");
delete store.Longu1L4097;
api.UMSX_Control("Long",95,false);
assert.equal(list(95,2).at(-1),"future");
assert.match(registry["UMS.VerifyError"],/Incomplete list Longu1/);
registry["UMS.VerifyError"]="";
delete registry["UMS.list.53.1.1"];
api.UMSX_Control("Missing",53,true);
assert.equal(store.Missingu1List,undefined);
assert.equal(store.Missingu2List,2);
assert.match(registry["UMS.FieldReport"],/List label not observed/);
console.log("PASS 4097 list entries, empty label, missing tail, independent player capture");
// The registry runs before expanded controls. Never validate the selection
// against the shorter future list or fill a second copy of the label bank.
load('Presentation','ums_controlIO');
const previousExists=api.UMSX_BankKeyExists;
Object.assign(api,{StringLength:s=>s.length,StringSub:(s,a,b)=>s.slice(a-1,b),ums_dest:[0,2,1],ums_src:store,ums_sec:'live',ums_controlsApplied:0,ums_human:()=>true,
 UMSX_BankKeyExists:(b,s,k)=>previousExists(b,s,k)||Object.hasOwn(store,k)});
for(const expanded of [true,false]){
 const key=expanded?'control_fieldA':'VlistRegistry';
 const field=expanded?'fieldA':'';
 const id=expanded?162:163;
 api.UMSX_AddItem(id,[1,2],'row A');
 api.UMSX_AddItem(id,[1],'row B');
 api.DialogControlSelectItem(id,[1],2);
 if(expanded)api.UMSX_Control(field,id,true);
 api.ums_controlIO(id,key,true);
 assert.equal(store[key+'_1RowsList'],expanded?undefined:3,'duplicate or missing label record');
 assert.equal(store[key+'_2RowsList'],expanded?undefined:2,'missing second seat');
 // Validate both viewers before applying any flags or replacing a list.
 const apply=api.UMSX_ApplyFlags;
 let writes=0;
 api.UMSX_ApplyFlags=(...args)=>{writes++;apply(...args)};
 const prefix=expanded?field+'u2':key+'_2Rows';
 loseHeaders(prefix,()=>api.ums_controlIO(id,key,false));
 if(expanded)loseHeaders(prefix,()=>api.UMSX_Control(field,id,false));
 assert.equal(writes,0);
 const oldCount=store[prefix+'List'];
 store[prefix+'List']=1;
 api.ums_controlIO(id,key,false);
 assert.match(registry['UMS.VerifyError'],/Incomplete list/);
 assert.equal(writes,0);
 store[prefix+'List']=oldCount;
 registry['UMS.VerifyError']='';
 for(const part of ['Selected','List','L1']){
  const damaged=(expanded?field+'u2':key+'_2Rows')+part;
  const old=store[damaged];
  assert.notEqual(old,undefined);
  delete store[damaged];
  registry['UMS.VerifyError']='';
  if(expanded)api.UMSX_Control(field,id,false);
  else api.ums_controlIO(id,key,false);
  assert.match(registry['UMS.VerifyError'],/Incomplete list/);
  assert.equal(writes,0,damaged);
  store[damaged]=old;
 }
 registry['UMS.VerifyError']='';
 api.UMSX_ApplyFlags=apply;
 for(let pass=0;pass<100;pass++){
  api.UMSX_RemoveAllItems(id,[1,2]);
  api.UMSX_AddItem(id,[1,2],'future');
  api.ums_controlIO(id,key,false);
  assert.equal(registry['UMS.VerifyError'],'','early selection against future list');
  if(expanded)api.UMSX_Control(field,id,false);
  assert.deepEqual(list(id,2),['row A','row B']);
  assert.deepEqual(list(id,1),['row A']);
  assert.equal(mirror[id+'selected2'],2);
  assert.equal(registry['UMS.VerifyError'],'');
 }
}
// A zero-row snapshot is different from a legacy selection-only record.
api.ums_controlIO(164,"emptyList",true);
assert.equal(store.emptyList_1RowsList,1);
api.UMSX_AddItem(164,[1,2],"future");
loseHeaders("emptyList_2Rows",()=>api.ums_controlIO(164,"emptyList",false));
assert.deepEqual(list(164,2),["future"]);
api.ums_controlIO(164,"emptyList",false);
assert.deepEqual(list(164,1),[]);
assert.deepEqual(list(164,2),[]);
assert.equal(registry["UMS.VerifyError"],"");
delete store.UISeats48VlistRegistry;
delete store.VlistRegistry_1RowsList;
delete store.VlistRegistry_2RowsList;
api.DialogControlClearSelectedItem(163,[2]);
api.ums_controlIO(163,"VlistRegistry",false);
assert.equal(mirror["163selected2"],2);
assert.equal(registry["UMS.VerifyError"],"");
api.UMSX_BankKeyExists=previousExists;
console.log('PASS missing list headers and reduced count rejected before registry, grid or Expanded writes');
console.log('PASS selected last row after deletion x100 for registry and expanded lists with seat remap');
// Readback of 6, 11, 12, 13, 14 and 15 is forbidden even on ordinary buttons.
assert.equal(mirror['94selected1'],1);
assert.equal(mirror['94selected2'],0);
Object.assign(api,{
 c_triggerControlPropertyColor:6,c_triggerControlPropertyTooltip:11,
 DialogControlGetType:()=>1,DataTableSetColor:api.DataTableSetString,DataTableGetColor:api.DataTableGetString,
 DataTableSetBool:api.DataTableSetString,DataTableGetBool:api.DataTableGetString,
 UMS_SaveColor:api.UMS_SaveString,UMS_LoadColor:api.UMS_LoadString,
 DialogControlSetVisible:(id,pg,v)=>mirror[id+'visible'+pg]=v,
 DialogControlSetEnabled:(id,pg,v)=>mirror[id+'enabled'+pg]=v,
 DialogControlSetSize:(id,pg,w,h)=>mirror[id+'size'+pg]=[w,h],
 DialogControlSetPropertyAsColor:(id,k,pg,v)=>mirror[id+'color'+pg]=v,
 DialogControlSetPropertyAsText:(id,k,pg,v)=>mirror[id+'tip'+pg]=v
});
load('Tracked','UMSX_RememberText',...['Visible','Enabled','Size','PropertyAsText','PropertyAsColor'].map(s=>'UMSX_DialogControlSet'+s));
api.UMSX_DialogControlSetVisible(100,[1],false);
api.UMSX_DialogControlSetEnabled(100,[1],true);
api.UMSX_DialogControlSetSize(100,[1],0,18);
api.UMSX_DialogControlSetPropertyAsColor(100,6,[1],'red');
api.UMSX_DialogControlSetPropertyAsText(100,11,[1],'');
load('Tracked','UMSX_DialogControlSetPropertyAsBool','UMSX_libNtve_gf_SetDialogItemDesaturated');
Object.assign(api,{c_triggerControlPropertyDesaturated:37,
 DialogControlSetPropertyAsBool:(id,k,pg,v)=>{for(const p of pg)mirror[id+'gray'+p]=v}});
for(const gray of [false,true]){
 api.UMSX_libNtve_gf_SetDialogItemDesaturated(110,gray,[1]);
 api.UMSX_DialogControlSetPropertyAsBool(111,37,[1],!gray);
 api.UMSX_Control('HeroA',110,true);
 api.UMSX_Control('HeroB',111,true);
 api.UMSX_libNtve_gf_SetDialogItemDesaturated(110,!gray,[1]);
 api.UMSX_libNtve_gf_SetDialogItemDesaturated(111,gray,[1]);
 api.UMSX_Control('HeroA',112,false);
 api.UMSX_Control('HeroB',113,false);
 assert.equal(mirror['112gray2'],gray);
 assert.equal(mirror['113gray2'],!gray);
 assert(!('112gray1' in mirror));
}
// Enabled and clickable are independent. Execute the actual SDK wrappers
// and inspect the native setter arguments after a player and ID swap.
{
 api.c_triggerControlPropertyHotkey=65;
 const oldBool=api.DialogControlSetPropertyAsBool,oldInt=api.DialogControlSetPropertyAsInt;
 const calls=[];
 api.DialogControlSetPropertyAsBool=api.DialogControlSetPropertyAsInt=(id,property,pg,value)=>{
  for(const p of pg)calls.push([id,p,property,value]);
 };
 load('Tracked','UMSX_DialogControlSetPropertyAsInt',
  ...['AcceptMouse','AllowedMouseButtons','ClickOnDown','Hotkey'].map(n=>'UMSX_libNtve_gf_SetDialogItem'+n));
 function change(id,p,on){
  api.UMSX_libNtve_gf_SetDialogItemAcceptMouse(id,on,[p]);
  api.UMSX_libNtve_gf_SetDialogItemAllowedMouseButtons(id,on?3:0,[p]);
  api.UMSX_libNtve_gf_SetDialogItemClickOnDown(id,!on,[p]);
  api.UMSX_libNtve_gf_SetDialogItemHotkey(id,on?0:-1,[p]);
 }
 for(const on of [true,false]){
  change(130,1,on);
  change(130,2,!on);
  api.UMSX_Control('Pointer',130,true);
  for(let i=0;i<100;i++){
   change(131,2,!on);
   change(131,1,on);
   calls.length=0;
   api.UMSX_Control('Pointer',131,false);
   assert.equal(registry['UMS.VerifyError'],'');
   assert.equal(calls.length,8);
   for(const [p,active] of [[2,on],[1,!on]]){
    for(const [name,value] of [['AcceptMouseTarget',active],['AllowedButtons',active?3:0],['ClickOnDown',!active],['Hotkey',active?0:-1]]){
     const prop=api['c_triggerControlProperty'+name];
     assert.deepEqual(calls.filter(c=>c[1]===p&&c[2]===prop),[[131,p,prop,value]]);
    }
   }
  }
 }
 api.UMSX_libNtve_gf_SetDialogItemHotkey(132,31,[1]);
 const beforeUnknown=api.uxUnknown;
 calls.length=0;
 api.UMSX_Properties("noPriorHotkey","UMS.ui.132.1",132,1,[1],false);
 assert.equal(api.uxUnknown,beforeUnknown+1);
 assert.deepEqual(calls,[],"unknown inherited binding must not be guessed");
 console.log("PASS inherited hotkey replacement reported even when the saved property mask is empty");
 api.DialogControlSetPropertyAsBool=oldBool;
 api.DialogControlSetPropertyAsInt=oldInt;
 console.log('PASS mouse acceptance, button mask, down events and hotkeys x100 in both directions across remapped controls');
}
load('Tracked','UMSX_DialogControlSetPropertyAsFixed','UMSX_libNtve_gf_SetDialogItemMaximumValue','UMSX_libNtve_gf_SetDialogItemCurrentValue');
Object.assign(api,{DataTableSetFixed:api.DataTableSetString,DataTableGetFixed:api.DataTableGetString,
 DialogControlSetPropertyAsFixed:(id,prop,pg,value)=>mirror[id+'prop'+prop]=value});
api.UMSX_libNtve_gf_SetDialogItemMaximumValue(120,12,[1]);
api.UMSX_libNtve_gf_SetDialogItemCurrentValue(120,0,[1]);
api.UMSX_Control('Slider',120,true);
api.UMSX_Control('Slider',121,false);
assert.equal(mirror['121prop'+api.c_triggerControlPropertyValue],0);
assert.equal(mirror['121prop'+api.c_triggerControlPropertyMaxValue],12);
// Numeric zero was explicitly saved. Losing that payload must not
// silently turn the bank fallback into an apparently correct restore.
assert.equal(store.Slideru1Prop8,0);
delete store.Slideru1Prop8;
mirror["121prop"+api.c_triggerControlPropertyValue]=5;
registry["UMS.VerifyError"]="";
api.UMSX_Control("Slider",121,false);
assert.match(registry["UMS.VerifyError"],/Missing control payload FSlideru1Prop8/);
assert.equal(mirror["121prop"+api.c_triggerControlPropertyValue],5);
store.Slideru1Prop8=0;
registry["UMS.VerifyError"]="";
{
 load('Tracked','UMSX_libNtve_gf_SetDialogItemMinimumValue');
 const oldKind=api.DialogControlGetType, oldWrite=api.DialogControlSetPropertyAsFixed;
 const oldRead=api.DialogControlGetPropertyAsFixed;
 const range=new Map();
 api.DialogControlGetType=()=>api.c_triggerControlTypeProgressBar;
 api.DialogControlSetPropertyAsFixed=(id,k,group,value)=>{
  for(const seat of group)range.set([id,k,seat].join(),value);
 };
 api.DialogControlGetPropertyAsFixed=(id,k,p)=>range.get([id,k,p].join())??0;
 function setMeter(id,p,shown,value){
  api.UMSX_libNtve_gf_SetDialogItemMinimumValue(id,-p,[p]);
  api.UMSX_libNtve_gf_SetDialogItemMaximumValue(id,100*p,[p]);
  api.UMSX_libNtve_gf_SetDialogItemCurrentValue(id,value,[p]);
  api.UMSX_DialogControlSetVisible(id,[p],shown);
 }
 for(const initial of [false,true]){
  setMeter(140,1,initial,0);
  setMeter(140,2,!initial,75);
  api.UMSX_Control("ProjectedMeter",140,true);
  for(let n=0;n<100;n++){
   setMeter(141,1,initial,25);
   setMeter(141,2,!initial,40);
   api.UMSX_Control("ProjectedMeter",141,false);
   assert.equal(registry["UMS.VerifyError"],"");
   for(const p of [1,2]){
    const read=prop=>api.DialogControlGetPropertyAsFixed(141,api["c_triggerControlProperty"+prop],3-p);
    assert.equal(api.DialogControlIsVisible(141,3-p),p===1?initial:!initial);
    assert.equal(read("MinValue"),-p);
    assert.equal(read("MaxValue"),100*p);
    assert.equal(read("Value"),p===1?0:75);
   }
  }
 }
 Object.assign(api,{DialogControlGetType:oldKind,DialogControlSetPropertyAsFixed:oldWrite,DialogControlGetPropertyAsFixed:oldRead});
 console.log("PASS progress bar visibility and zero values across remapped IDs and seats x100 both ways");
}
// Derive the expected bank prefix from each actual writer. All values
// are deliberately zero-like. Test absence separately from those values.
const propertyWrites=new Map();
const propsBody=trackedSource.match(/^void UMSX_Properties\([^]*?^}/m)[0];
for(const [,type,bit] of propsBody.matchAll(/UMS_Save(\w+)\(k\+"(\d+)"/g)){
 const prefix={Real:"F",Int:"I",Bool:"B",String:"S",Text:"NameT",Color:"C"}[type];
 assert(prefix);
 if(propertyWrites.has(+bit))assert.equal(propertyWrites.get(+bit),prefix);
 propertyWrites.set(+bit,prefix);
}
assert.equal(propertyWrites.size,28);
const realExists=api.UMSX_BankKeyExists, declared=new Set();
api.UMSX_BankKeyExists=(_,s,k)=>declared.has(k);
store.AuditProp=0;
for(const [bit,prefix] of propertyWrites){
 store.AuditProp|=bit;
 declared.add(prefix+"AuditProp"+bit);
}
assert(api.UMSX_ControlPayload("Audit"));
for(const name of [...declared]){
 declared.delete(name);
 assert(!api.UMSX_ControlPayload("Audit"));
 assert.equal(registry["UMS.VerifyError"],"Missing control payload "+name);
 declared.add(name);
}
for(const invalid of [-1,268435456]){
 store.AuditProp=invalid;
 assert(!api.UMSX_ControlPayload("Audit"));
}
delete store.AuditProp;
for(const value of [-1,0,1,2,3]){
 store.AuditGray=value;
 assert.equal(api.UMSX_ControlPayload("Audit"),value>=0 && value<=2);
}
delete store.AuditGray;
api.UMSX_BankKeyExists=realExists;
registry["UMS.VerifyError"]="";
console.log("PASS all 26 declared control property payloads checked by bank type before replay");
console.log('PASS hero portrait saturation rewinds in both directions after seat and control remapping');
api.UMSX_Control('Widget',100,true);
// Damage the second saved seat. The first mapped player must not change.
for(const [flag,suffix,value] of [
 ['HasC','C','red'],['HasW','W',0],['HasW','H',18],
 ['HasImage','Image',''],['HasT','T','']
]){
 const before={...store};
 store['Widgetu2'+flag]=true;
 if(flag==='HasW') Object.assign(store,{Widgetu2W:0,Widgetu2H:18});
 delete store['Widgetu2'+suffix];
 mirror['101enabled2']=false;
 registry['UMS.VerifyError']='';
 api.UMSX_Control('Widget',101,false);
 assert.match(registry['UMS.VerifyError'],/Missing .*Widgetu2/,suffix);
 assert.equal(mirror['101enabled2'],false,suffix);
 store['Widgetu2'+suffix]=value;
 assert(api.UMSX_ControlPayload('Widgetu2'));
 for(const k of Object.keys(store))if(!(k in before))delete store[k];
 Object.assign(store,before);
 registry['UMS.VerifyError']='';
}
console.log('PASS second seat color, width, height, image and tooltip validated before any control writes');

api.UMSX_Control('Widget',101,false);
assert.equal(mirror['101visible2'],false);assert.equal(mirror['101enabled2'],true);
assert.equal(mirror['101tip2'],'');assert.equal(mirror['101color2'],'red');
assert.deepEqual(mirror['101size2'],[0,18]);assert.equal(mirror['101visible1'],true);
console.log('PASS mirrored UI writes, missing values, hidden and zero bounds, empty tooltip, player swap');

// A matching first seat must not mask corrupt data in another seat.
// Put a future value in the UI to detect even a partial write on rejection.
assert(store.Widgetu1Type>0 && store.Widgetu2Type===store.Widgetu1Type);
const savedType=store.Widgetu2Type;
for (const corruptType of [savedType+1,-1]) {
    store.Widgetu2Type=corruptType;
    mirror["101enabled2"]=false;
    registry["UMS.VerifyError"]="";
    const queued=api.uxLayoutCount;
    api.UMSX_Control("Widget",101,false);
    assert.match(registry["UMS.VerifyError"],/Control type mismatch Widget P2/);
    assert.equal(mirror["101enabled2"],false);
    assert.equal(api.uxLayoutCount,queued);
}
store.Widgetu2Type=savedType;
const savedFlags=store.Widgetu2Flags;
assert.equal(store.WidgetSeats48,7);
for (const mask of [0,1,3,6,15,-1,7]) {
    const queued=api.uxLayoutCount;
    store.WidgetSeats48=mask;
    if(mask===7){ delete store.Widgetu2Type; delete store.Widgetu2Flags; }
    mirror["101enabled2"]=false;
    registry["UMS.VerifyError"]="";
    api.UMSX_Control("Widget",101,false);
    assert.match(registry["UMS.VerifyError"],mask===7?/Missing control type Widget P2/:/Invalid control roster Widget/);
    assert.equal(mirror["101enabled2"],false);
    assert.equal(api.uxLayoutCount,queued);
}
store.Widgetu2Type=savedType;
store.Widgetu2Flags=savedFlags;
delete store.WidgetSeats48;
registry["UMS.VerifyError"]="";
api.UMSX_Control("Widget",101,false);
assert.equal(registry["UMS.VerifyError"],"");
assert.equal(mirror["101enabled2"],true);
store.WidgetSeats48=7;
console.log("PASS Expanded detects whole missing seat, stale extra rows, zero or invalid mask and accepts legacy data");
for(const bad of [undefined,0,1,4,8,11+16,-1]){
    if(bad===undefined)delete store.Widgetu2Flags;
    else store.Widgetu2Flags=bad;
    mirror["101enabled2"]=false;
    registry["UMS.VerifyError"]="";
    const queued=api.uxLayoutCount;
    api.UMSX_Control("Widget",101,false);
    assert.match(registry["UMS.VerifyError"],/Invalid control flags Widget P2/);
    assert.equal(mirror["101enabled2"],false);
    assert.equal(api.uxLayoutCount,queued);
}
store.Widgetu2Flags=savedFlags;
delete store.Widgetu2Type;
registry["UMS.VerifyError"]="";
api.UMSX_Control("Widget",101,false);
assert.match(registry["UMS.VerifyError"],/Missing control type Widget P2/);
assert.equal(mirror["101enabled2"],false);
store.Widgetu2Type=savedType;
console.log("PASS missing control type and invalid seat flags rejected before changing another player");
registry["UMS.VerifyError"]="";
const readSeatInt=api.UMS_LoadInt, typeReads=[];
api.UMS_LoadInt=k=>{
 if(/^Widgetu[0-9]+Type$/.test(k))typeReads.push(k);
 return readSeatInt(k);
};
api.UMSX_Control("Widget",101,false);
api.UMS_LoadInt=readSeatInt;
assert.deepEqual(typeReads,["Widgetu1Type","Widgetu2Type"]);
assert.equal(mirror["101enabled2"],true);
console.log("PASS mixed control kinds rejected before writing any seat or queuing layout");
const beforeMismatch={...mirror};
const originalKind=api.DialogControlGetType;
api.DialogControlGetType=()=>777;
api.UMSX_Control("Widget",101,false);
assert.match(registry["UMS.VerifyError"],/Control type mismatch Widget/);
assert.deepEqual(mirror,beforeMismatch);
api.DialogControlGetType=originalKind;
registry["UMS.VerifyError"]="";
console.log("PASS reused control IDs cannot receive saved flags or properties from a different kind");
const catalog={1:'10',2:'35'};
Object.assign(api,{uxCatalog:[],uxOwner:[],uxEntry:[],uxPath:[],uxOriginal:[],uxFields:0,UMS_GetMappedPlayer:p=>p,
 CatalogReferenceGet:(k,p)=>catalog[p],CatalogReferenceSet:(k,p,v)=>{catalog[p]=v;return true},
 CatalogReferenceModify:(k,p,v,op)=>{catalog[p]=String(+catalog[p]+Number(v));return true}
});
Object.assign(api,{StringLength:s=>s.length,DataTableSetInt:(_,k,v)=>registry[k]=v,
 DataTableGetInt:(_,k)=>registry[k]??0,DataTableGetString:(_,k)=>registry[k]??'',
 DataTableValueRemove:(_,k)=>delete registry[k]});
load('Tracked','UMSX_FieldKey','UMSX_Field','UMSX_Changed','UMSX_PrimeCatalog','UMSX_CatalogReferenceSet','UMSX_CatalogReferenceModify','UMSX_SaveFields','UMSX_RewindFields','UMSX_LoadFields');
{
 const links=new Map();
 let fail=false;
 Object.assign(api,{
  StringToInt:Number,
  CatalogLinkReplacement:(p,c,id)=>links.get([p,c,id].join('/'))??'',
  CatalogLinkReplace:(p,c,id,v)=>{if(!fail)links.set([p,c,id].join('/'),v)}
 });
 load('Tracked','UMSX_CatalogLinkReplace');
 const put=api.UMSX_CatalogLinkReplace, get=api.CatalogLinkReplacement;
 api.UMSX_SaveFields();
 const empty={...store};
 fail=true;
 put(1,3,'A','B');
 assert.equal(api.uxFields,0);
 fail=false;
 put(1,3,'A','B');
 put(1,3,'A','C');
 put(1,4,'A','D');
 api.UMSX_SaveFields();
 assert.equal(store.XC,2);
 validateRows(Object.entries(store).filter(([k])=>k.startsWith('XC')).map(([k,v])=>[(typeof v==='number'?'I':'S')+k,v]));
 console.log("PASS actual catalog replacement writer output accepted by both bank validation paths");
 for(let i=0;i<100;i++){
  put(1,3,'A','');
  put(2,3,'A','Z');
  api.UMSX_LoadFields();
  assert.equal(get(1,3,'A'),'C');
  assert.equal(get(1,4,'A'),'D');
  assert.equal(get(2,3,'A'),'');
  assert.equal(api.uxFields,2);
 }
 api.UMS_GetMappedPlayer=p=>3-p;
 api.UMSX_LoadFields();
 assert.equal(get(1,3,'A'),'');
 assert.equal(get(2,3,'A'),'C');
 api.UMS_GetMappedPlayer=p=>p;
 Object.assign(store,empty);
 fail=true;
 api.UMSX_LoadFields();
 assert.match(registry['UMS.VerifyError'],/baseline mismatch P2 A 4/);
 registry['UMS.VerifyError']='';
 fail=false;
 api.UMSX_LoadFields();
 assert.equal(get(2,3,'A'),'');
 assert.equal(api.uxFields,0);
 console.log('PASS link replacements across catalogs, 100 restores, seat remap and failed reset retry');
}
{
 const original={...store};
 api.UMSX_SaveFields();
 for(let i=0;i<100;i++){
   // Purchase (+5), then override. The journal baseline already includes +5.
   catalog[1]='15';
   api.UMSX_CatalogReferenceSet('damage',1,'90');
   assert.equal(api.UMSX_RewindFields(),true);
   catalog[1]=String(Number(catalog[1])-5);
   api.UMSX_LoadFields();
   assert.equal(catalog[1],'10');
   assert.equal(api.uxFields,0);
 }
 // An earlier override in the checkpoint wins after technology restoration.
 api.UMSX_CatalogReferenceSet('damage',1,'31');
 api.UMSX_SaveFields();
 catalog[1]='36';
 assert.equal(api.UMSX_RewindFields(),true);
 catalog[1]='10';
 api.UMSX_LoadFields();
 assert.equal(catalog[1],'31');
 assert.equal(api.UMSX_RewindFields(),true);
 Object.assign(store,original);
 console.log('PASS future catalog overrides rewound before tech changes and saved overrides applied last');
}
{
 const originals={...api}, saved={...store};
 let fields=[10,20,30],writes=0,reads=0;
 Object.assign(api,{
   c_maxPlayers:3,c_catalogFieldTypeFixed:3,c_catalogFieldTypeFloat:5,
   c_catalogFieldTypeIntSigned:7,c_catalogFieldTypeIntUnsigned:8,
   CatalogEntryIsValid:(c,e)=>e==='Test',CatalogEntryScope:()=> 'CUnit',
   CatalogFieldExists:(s,p)=>p!=='Invalid',CatalogFieldIsArray:(s,p)=>p==='Array',
   CatalogFieldTypeCategory:(s,p)=>p==='Name'?1:3,
   CatalogFieldValueGet:(c,e,k,p)=>{reads++;return String(fields[p]);},
   CatalogFieldValueSet:(c,e,k,p,v)=>{writes++;fields[p]=Number(v);return true;}
 });
 load('Tracked','UMSX_CatalogFieldValueSet');
 for(const k of ['Invalid','Name','Array']) api.UMSX_PrimeCatalog(2,'Test',k,0,2);
 api.UMSX_PrimeCatalog(2,'Absent','Speed',0,2);
 assert.equal(reads,0);
 api.UMSX_PrimeCatalog(2,'Test','Speed',0,2);
 api.UMSX_PrimeCatalog(2,'Test','Speed',1,1);
 assert.equal(reads,3);
 api.UMSX_SaveFields();
 api.UMSX_LoadFields();
 assert.equal(writes,0);
 for(let i=0;i<100;i++){
   if(i%2) fields[1]+=5;
   api.UMSX_CatalogFieldValueSet(2,'Test','Speed',1,'99');
   if(!(i%2)) fields[1]+=5;
   assert.equal(api.UMSX_RewindFields(),true);
   fields[1]-=5;
   api.UMSX_LoadFields();
   assert.deepEqual(fields,[10,20,30]);
   assert.equal(api.uxFields,3);
 }
 assert.equal(api.UMSX_RewindFields(),true);
 Object.assign(api,originals);
 Object.assign(store,saved);
 console.log('PASS numeric catalog probe x100 before and after purchase, no redundant writes or invalid reads');
}
api.UMSX_CatalogReferenceModify('damage',1,5,0);
api.UMSX_CatalogReferenceModify('damage',1,7,0);
api.UMSX_SaveFields();
api.UMSX_CatalogReferenceSet('damage',2,'0');
for(let i=0;i<20;i++){api.UMSX_LoadFields();assert.deepEqual(catalog,{1:'22',2:'35'});assert.equal(api.uxFields,1)}
console.log('PASS catalog baseline rewind and 20 absolute restores without stacking');
{
 const originals = {...api};
 const field = ['0','4.25','5.75'];
 const real = 'libNtve_gf_Catalog';
 const names = ['FieldValueSetAsReal','FieldValueModifyBasedOnDefaultValue',
                'ReferenceSetAsReal','ReferenceModifyBasedOnDefaultValue'];
 Object.assign(api,{
  CatalogFieldValueGet:(c,e,k,p)=>field[p],
  CatalogFieldValueSet:(c,e,k,p,v)=>{field[p]=v;return true},
  [real+names[0]]:(c,e,k,p,v)=>e!=='invalid' && api.CatalogFieldValueSet(c,e,k,p,String(v)),
  [real+names[1]]:(c,e,k,p,v,op)=>op===3 && api.CatalogFieldValueSet(c,e,k,p,String(3*v)),
  [real+names[2]]:(e,p,v)=>api.CatalogReferenceSet(e,p,String(v)),
  [real+names[3]]:(e,p,v,op)=>op===2 && api.CatalogReferenceSet(e,p,String(5-v))
 });
 const adapters=names.map(n=>'UMSX_'+real+n);
 load('Tracked','UMSX_CatalogFieldValueSet',...adapters);
 const [set,modify,ref,adjust]=adapters.map(n=>api[n]);
 const args=[3,'effect','ArmorReduction'];
 assert.equal(set(3,'invalid','ArmorReduction',1,27),false);
 assert.equal(api.uxFields,1);
 assert.equal(set(...args,1,1.25),true);
 assert.equal(adjust('damage',1,.75,2),true);
 api.UMSX_SaveFields();
 for(let i=0;i<100;i++){
   assert.equal(modify(...args,2,2.25,3),true);
   assert.equal(field[2],'6.75');
   assert.equal(ref('damage',1,0),true);
   assert.equal(set(...args,1,0),true);
   api.UMSX_LoadFields();
   assert.deepEqual(field,['0','1.25','5.75']);
   assert.deepEqual(catalog,{1:'4.25',2:'35'});
   assert.equal(api.uxFields,2);
 }
 const saved={...store};
 const values=new Map();
 api.CatalogFieldValueGet=(cat,id,path,p)=>values.get(JSON.stringify([cat,id,path,p]))??'0';
 api.CatalogFieldValueSet=(cat,id,path,p,v)=>{values.set(JSON.stringify([cat,id,path,p]),v);return true};
 // Existing two fields have independent baselines. Extend the journal far past 1024.
 api.CatalogFieldValueSet(...args,1,'1.25');
 for(let i=0;i<2048;i++) set(1,'id'+i,'Cost[0]',2,i+.25);
 set(1,'AB','C',2,5);
 set(1,'A','BC',2,9);
 assert.equal(api.uxFields,2052);
 api.UMSX_SaveFields();
 assert.equal(store.XC,2052);
 assert.equal(store.XC2051V,'9');
 for(let i=0;i<2048;i++) set(1,'id'+i,'Cost[0]',2,0);
 api.UMSX_LoadFields();
 for(let i=0;i<2048;i++) assert.equal(api.CatalogFieldValueGet(1,'id'+i,'Cost[0]',2),String(i+.25));
 assert.equal(api.CatalogFieldValueGet(1,'AB','C',2),'5');
 assert.equal(api.CatalogFieldValueGet(1,'A','BC',2),'9');
 Object.assign(store,saved);
 api.UMSX_LoadFields();
 assert.equal(api.uxFields,2);
 assert.equal(api.CatalogFieldValueGet(1,'AB','C',2),'0');
 assert.equal(Object.keys(registry).filter(k=>k.startsWith('UMS.XC.')).length,12);
 console.log('PASS 2052 catalog fields, composite identities and rollback to a smaller journal');
 // A later catalog setter may affect an already replayed field.
 const normalSet=api.CatalogFieldValueSet;
 api.CatalogFieldValueSet=(cat,id,path,p,v)=>{
   if (v==='1.25') catalog[1]='999';
   return normalSet(cat,id,path,p,v);
 };
 api.UMSX_LoadFields();
 assert.match(registry['UMS.VerifyError'],/Catalog mismatch P1 damage .*expected 4.25 got 999/);
 assert.match(registry['UMS.CatalogReport'],/Failed  1$/);
 registry['UMS.VerifyError']='';
 api.CatalogFieldValueSet=normalSet;
 api.UMSX_LoadFields();
 assert.equal(catalog[1],'4.25');
 assert.match(registry['UMS.CatalogReport'],/Failed  0$/);
 console.log('PASS final catalog readback detects later conflicting writes and recovers');
 api.CatalogFieldValueSet=()=>false;
 api.UMSX_LoadFields();
 assert.match(registry['UMS.VerifyError'],/baseline mismatch P1 effect ArmorReduction/);
 registry['UMS.VerifyError']='';
 Object.assign(api,originals);
 console.log('PASS four NativeLib catalog writers, rejected writes, player isolation, 100 rollbacks and failed baseline');
}

const ops=[];
const q={...api,CatalogEntryScope:(_,id)=>id.endsWith('Harvest')?'CAbilHarvest':'CAbilEffectInstant',
 ums_unitField:()=>'3',ums_get:k=>({o1_1:'SCVHarvest 1 2 8',o1_2:'CustomHarvest 0 2 8',o1_3:'BlinkInstant 0 2 8'})[k]??'',
 UnitQueueGetProperty:()=>0,ums_int:()=>0,UnitOrderIsValid:()=>true,
 UnitIssueOrder:(_,o)=>{ops.push(o);return true}};
vm.runInNewContext(api.UMSX_TargetKind.toString()+'\n'+api.ums_commands.toString(),q);
q.ums_commands(2,'1');
assert.equal(ops.length,3);assert.equal(ops[0].length,1);assert.equal(ops[1].length,2);assert.equal(ops[2].length,1);
console.log('PASS return cargo has no target, gather retains mineral, instant strips implicit target');

// Execute the same guards that Expanded calls from the mission.
const lights=[], rectangles=[], pans=[];
Object.assign(api,{
 uxAuthoredLight:'',uxRestoreLight:'',c_gameCatalogLight:1,
 CatalogEntryIsValid:(_,id)=>['Day','Night','UMSResumeGray'].includes(id),
 GameSetLighting:(id,duration)=>lights.push([id,duration]),
 RegionGetBoundsMin:r=>r.slice(0,2),RegionGetBoundsMax:r=>r.slice(2),
 PointGetX:p=>p[0],PointGetY:p=>p[1],RegionRect:(...args)=>args,
 RegionPlayableMapSet:r=>rectangles.push(r),UMSX_CameraPan:(p,pos)=>pans.push(pos),
 UnitGetPosition:u=>{assert.ok(u);return u.pos}
});
load('Tracked','UMSX_GameSetLighting','UMSX_Gray','UMSX_OrderAtUnit','UMSX_PanToUnit','UMSX_RegionPlayableMapSet');
function resume(){api.UMSX_Gray(true);api.UMSX_Gray(false)}
resume();
assert.deepEqual(lights,[]);
api.UMSX_GameSetLighting('Day',0);
resume();
assert.deepEqual(lights,[['Day',0],['UMSResumeGray',0],['Day',0.8]]);
api.UMSX_Gray(true);
api.UMSX_GameSetLighting('Night',1);
api.UMSX_Gray(false);
assert.deepEqual(lights.at(-1),['Night',1]);
console.log('PASS gray transition restores only known lighting and respects a new authored cue');
api.UMSX_RegionPlayableMapSet(null);
api.UMSX_RegionPlayableMapSet([1,1,1,23]);
api.UMSX_RegionPlayableMapSet([1,0,257,64]);
api.UMSX_RegionPlayableMapSet([0,0,256,256]);
api.UMSX_RegionPlayableMapSet([3,5,21,28]);
assert.deepEqual(rectangles,[[1,1,255,64],[1,1,255,255],[3,5,21,28]]);
assert.equal(api.UMSX_OrderAtUnit(1,[],null,0),false);
api.UMSX_PanToUnit(1,null);
api.UMSX_PanToUnit(1,{pos:[1,2]});
assert.deepEqual(pans,[[1,2]]);
console.log('PASS missing heroes and random targets are skipped and oversized map bounds are limited');

// A later timeline can pause a previously running survivor or create new units.
const world=Array.from({length:9000},(_,i)=>({paused:i%13===0,alive:true}));
const visible=new Map();
Object.assign(api,{
 c_targetFilterMissile:0,c_targetFilterDead:33,c_playerAny:-1,
 UnitGroup:()=>world,RegionEntireMap(){},UnitFilter(){},UnitGroupEmpty:()=>[],
 c_unitCountAll:0,UnitGroupCount:g=>g.length,UnitGroupUnit:(g,i)=>g[i-1],
 UnitGroupAdd:(g,u)=>g.push(u),UnitGroupHasUnit:(g,u)=>g.includes(u),
 UnitIsAlive:u=>u.alive,c_unitStatePaused:9,UnitTestState:u=>u.paused,
 UnitSetState:(u,kind,value)=>{assert.equal(kind,9);u.paused=value},
 uxRunning:null,uxPaused:null,uxClockLabel:0,uxEngineLabel:0,uxLastSecond:-1,
 c_triggerControlTypeLabel:5,c_triggerControlPropertyText:1,PlayerGroupAll:()=>1,
 DialogControlHookupStandard:(_,path)=>path.endsWith('UMSTime')?20:21,
 DialogControlSetVisible:(id,pg,state)=>visible.set(id,state),
 DialogControlSetPropertyAsText:(id,prop,pg,t)=>visible.set('text',t),
 StringToText:String
});
load('Tracked','UMSX_SnapshotPauses','UMSX_WasPaused','UMSX_ResetPauses','UMSX_RestorePause','UMSX_ApplyPauses','UMSX_ReleasePauses');
api.UMSX_SnapshotPauses();
const flags=world.map(u=>api.UMSX_WasPaused(u));
for(let turn=0;turn<20;turn++){
 api.UMSX_ResetPauses();
 world.forEach((unit,i)=>{unit.paused=!flags[i];api.UMSX_RestorePause(unit,flags[i])});
 api.UMSX_ReleasePauses();
 assert.deepEqual(world.map(u=>u.paused),flags);
}
console.log('PASS 9000 unit pause states through 20 rewinds, including previously frozen survivors');
load('Tracked','UMSX_ShowClock');
vm.runInNewContext(api.UMSX_ShowClock.toString().replace('seconds/60','Math.trunc(seconds/60)'),api);
api.UMSX_ShowClock(416);
assert.equal(visible.get('text'),'6:56');
api.UMSX_ShowClock(40);
assert.equal(visible.get('text'),'0:40');
assert.equal(visible.get(20),true);
assert.equal(visible.get(21),false);
api.UMSX_ShowClock(-1);
assert.equal(visible.get(20),false);
assert.equal(visible.get(21),true);
console.log('PASS restored mission clock replaces only the time label and releases it on close');

let stamp=0;
api.GameGetMissionTime=()=>stamp;
const transitions=[];
api.DialogControlFadeTransparency=(control,pg,duration,value)=>transitions.push([control,duration,value]);
for(const percent of [0,25,50,75,99]){
    const handle=100+percent, key="UMS.fade."+handle+".1", field="progress"+percent;
    stamp=0;
    api.UMSX_Fade(handle,[1],100,100);
    stamp=percent;
    api.UMSX_HoldControl(handle,true);
    api.UMSX_FadeIO(field,key,handle,[1],true);
    assert.equal(store[field+"now"],percent);
    assert.equal(store[field+"left"],100-percent);
    stamp+=123;
    api.uxHeld=true;
    api.UMSX_FadeIO(field,key,handle,[1],false);
    assert.deepEqual(transitions.at(-1),[handle,0,percent]);
    api.uxHeld=false;
    api.UMSX_HoldControl(handle,false);
    assert.deepEqual(transitions.at(-1),[handle,100-percent,100]);
    api.UMSX_Fade(handle,[1],4,0);
    stamp+=2;
    assert.equal(api.UMSX_FadeValue(key),percent/2);
}
// The menu can visit many static controls. None needs a player-by-player scan.
const oldExists=api.DataTableValueExists;
let staticChecks=0;
api.DataTableValueExists=(...args)=>{staticChecks++;return oldExists(...args)};
for(let i=10000;i<11000;i++)api.UMSX_HoldControl(i,true);
assert.equal(staticChecks,1000);
api.DataTableValueExists=oldExists;
console.log("PASS fades at 0/25/50/75/99 percent, held restore, replaced curve");

const chosen={name:'Repair',index:2,kind:2,target:84,player:1,flags:new Set([0,8,26])};
let orders=[chosen];
Object.assign(api,{
 c_cmdAlternate:0,c_cmdRepeat:17,c_cmdTargetSelf:19,c_cmdContinuous:20,c_cmdBuildOnSelf:24,
 c_cmdAttackOnce:26,c_cmdQueued:1,c_cmdUser:8,c_cmdStateExecuting:2,
 OrderGetFlag:(o,f)=>o.flags.has(f),OrderSetFlag:(o,f)=>o.flags.add(f),
 OrderSetPlayer:(o,p)=>o.player=p,OrderGetPlayer:o=>o.player,
 UnitOrderCount:()=>orders.length,UnitOrder:(_,i)=>orders[i],
 OrderGetAbilityCommand:o=>[o.name,o.index],AbilityCommandGetAbility:cmd=>cmd[0],
 AbilityCommandGetCommand:cmd=>cmd[1],OrderGetTargetType:o=>o.kind,OrderGetTargetUnit:o=>o.target,
 UnitOrderIsAcquired:()=>false,UnitCheckAbilCmdState:()=>true,ums_factory:()=>false,
 ums_uid:t=>t===84?8:0,ums_ref:t=>t===8?84:null,ums_unitField:()=>"1",
 OrderTargetingUnit:([name,index],target)=>({name,index,target,kind:2,flags:new Set()}),
 UnitOrderIsValid:()=>true,UMS_GetMappedPlayer:p=>p===1?2:p,ums_orderMatches:0,
 UnitIssueOrder:(_,o)=>{orders.push(o);return true;}
});
load("Tracked","UMSX_OrderFlags","UMSX_OrderApply");
load("Advanced","ums_snapshotOrders");
assert.equal(api.ums_snapshotOrders(2,'cast'),1);
assert.equal(store.ocast_1,"Repair 2 2 8 673 1");
orders=[];
for(let i=0;i<20;i++)api.ums_commands(2,'cast');
assert.equal(orders.length,1);
assert.equal(orders[0].player,2);
assert.deepEqual([...orders[0].flags],[0,26]);
assert.equal(api.ums_orderMatches,20);
assert.equal(api.ums_castEstimates,1);
console.log("PASS repair target, command flags, remapped issuer and no repeated cast x20");
let rolls=0;
Object.assign(api,{UnitIsAlive:u=>!!u,UnitGetPosition:u=>u,UnitGroupIssueOrder:()=>{rolls++;return true;}});
load("Tracked","UMSX_GroupOrderAtUnit");
assert(!api.UMSX_GroupOrderAtUnit(1,2,null,0));
assert(api.UMSX_GroupOrderAtUnit(1,2,84,0));
assert.equal(rolls,1);
console.log("PASS attack wave with an empty random target skips the invalid order");

load("Bank","ums_waitReady");
let checks=0, waited=0;
Object.assign(api,{
 c_timeReal:1,
 Wait:(dt,clock)=>{assert.equal(clock,1);waited+=dt},
 ums_fire:mode=>{
  assert.equal(mode,23);
  if(++checks<=2) api.DataTableSetString(true,'UMS.Block','Unsafe active handler #3');
 }
});
assert(api.ums_waitReady());
assert.equal(waited,.125);
api.ums_fire=()=>api.DataTableSetString(true,"UMS.Block","Unsafe active handler #3");
waited=0;
assert.equal(api.ums_waitReady(),false);
assert.equal(waited,.5);
api.ums_fire=()=>api.DataTableSetString(true,"UMS.Block","Missing reference");
assert.equal(api.ums_waitReady(),false);
assert.equal(waited,.5);
checks=0;
waited=0;
api.ums_fire=()=>{if (++checks<=48) api.DataTableSetString(true,"UMS.Block","Active dynamic handler gate");};
assert(api.ums_waitReady());
assert.equal(waited,3);
api.ums_fire=()=>api.DataTableSetString(true,"UMS.Block","Active dynamic handler loop");
waited=0;
assert.equal(api.ums_waitReady(),false);
assert.equal(waited,5);
console.log("PASS transient dispatch retries, persistent unsafe handler refused, unrelated refusal immediate");

// Dynamic image writes are tracked per player, including after a control gets a new ID.
load('Tracked','UMSX_RememberImage','UMSX_DialogControlSetPropertyAsString');
const paints=[];
Object.assign(api,{
 UMS_GetMappedPlayer:p=>3-p,c_triggerControlPropertyImage:4,DialogControlGetType:()=>api.c_triggerControlTypeImage,
 DialogControlGetPropertyAsString:()=>assert.fail('Unassigned image read'),
 DialogControlSetPropertyAsString:(id,prop,pg,value)=>paints.push([id,prop,pg,value]),
 PlayerGroupHasPlayer:(pg,p)=>pg.includes(p)
});
api.UMSX_DialogControlSetPropertyAsString(201,4,[2],'Wave.dds');
api.UMSX_Control('Wave',201,true);
api.UMSX_DialogControlSetPropertyAsString(201,4,[2],'Later.dds');
paints.length=0;
api.UMSX_Control('Wave',202,false);
assert.deepEqual(paints,[[202,4,[1],'Wave.dds']]);
assert.equal(registry['UMS.ui.202.1Image'],'Wave.dds');
console.log('PASS observed image remaps to new player and handle, unset texture untouched');

// A first purchase made after save is the first SetEnabled on the first button.
// Repeat on all seats, including a new round after restoring the previous purchase.
api.c_maxPlayers=4;
api.UMS_GetMappedPlayer=p=>p;
api.DialogControlGetType=()=>1;
api.DialogControlSetVisible=(id,pg,v)=>pg.forEach(p=>mirror[id+'visible'+p]=v);
api.DialogControlIsEnabled=(id,p)=>{
 assert('UMS.ui.'+id+'.'+p+'E' in registry,'unsafe getter on an unset enabled property');
 return mirror[id+'enabled'+p];
};
api.DialogControlIsVisible=(id,p)=>{
 assert('UMS.ui.'+id+'.'+p+'V' in registry,'unsafe getter on an unset visibility property');
 return mirror[id+'visible'+p];
};
api.DialogControlSetEnabled=(id,pg,v)=>pg.forEach(p=>mirror[id+'enabled'+p]=v);
for(const explicit of [false,true]){
 const first=explicit?710:610, second=first+1;
 const key=explicit?'Explicit':'Default';
 const status=()=>[1,2,3].map(p=>[first,second].map(id=>mirror[id+'enabled'+p]??true));
 const io=(k,save)=>[first,second].forEach((id,i)=>api.UMSX_Control(key+k+i,id,save));
 const buy=()=>{for(const p of [1,2,3]){
  api.UMSX_DialogControlSetEnabled(first,[p],false);
  api.UMSX_DialogControlSetEnabled(second,[p],true);
 }};
 if(explicit)api.UMSX_DialogControlSetEnabled(first,[1,2,3],true);
 api.UMSX_DialogControlSetEnabled(second,[1,2,3],false);
 const before=status();
 io('A',true);
 buy();
 const bought=status();
 io('B',true);
 for(let pass=0;pass<100;pass++){
  io('A',false);
  assert.deepEqual(status(),before);
  buy();
  assert.deepEqual(status(),bought);
  api.UMSX_DialogControlSetEnabled(second,[1,2,3],false);
  io('B',false);
  assert.deepEqual(status(),bought);
 }
}
assert.equal(registry['UMS.VerifyError'],'');
api.PlayerStatus=p=>p===1 ? 1 : 0;
api.UMSX_DialogControlSetEnabled(715,[2,3],false);
api.UMSX_DialogControlSetVisible(715,[3],false);
api.UMSX_SeatFlags("Vacant",715,true);
api.UMSX_DialogControlSetEnabled(715,[1,2,3],true);
api.UMSX_DialogControlSetVisible(715,[3],true);
api.UMSX_SeatFlags("Vacant",715,false);
assert.equal(mirror["715enabled1"],true);
assert.equal(mirror["715enabled2"],false);
assert.equal(mirror["715enabled3"],false);
assert.equal(mirror["715visible3"],false);
api.UMSX_SeatFlags("DefaultSeat",715,false);
assert.equal(mirror["715enabled2"],true);
assert.equal(mirror["715visible3"],true);
api.PlayerStatus=()=>1;
// All-player writes include non-user positions. A recycled numeric ID
// must not carry their masks into the replacement's next checkpoint.
{
 const playerType=api.PlayerType;
 api.PlayerType=p=>p===3?0:playerType(p);
 load('ForgetControl','UMSL47_ForgetControl');
 for(let i=0;i<100;i++){
  for(const id of [716,717]){
   api.UMSX_DialogControlSetEnabled(id,[1,3],false);
   api.UMSX_DialogControlSetVisible(id,[2,3],false);
  }
  api.UMSL47_ForgetControl(716);
  api.UMSX_SeatFlags('Fresh'+i,716,true);
  api.UMSX_SeatFlags('Peer'+i,717,true);
  for(const field of ['Off','Hide']){
   assert.equal(api.UMS_LoadInt('Fresh'+i+field),0,'stale seat '+field);
   assert.equal(api.UMS_LoadInt('Peer'+i+field),1<<3,'unrelated seat '+field);
  }
  api.UMSL47_ForgetControl(717);
 }
 // A fresh fade for one user reopens the per-ID clock. No transition
 // from the previous generation should then be paused on another seat.
 const fade=api.DialogControlFadeTransparency;
 const held=[];
 api.DialogControlFadeTransparency=(id,[seat],duration,value)=>held.push([id,seat]);
 api.UMSX_Fade(716,[3],100,80);
 api.UMSL47_ForgetControl(716);
 api.UMSX_Fade(716,[1],50,20);
 held.length=0;
 api.UMSX_HoldControl(716,true);
 api.UMSX_HoldControl(716,false);
 assert.deepEqual(held,[[716,1],[716,1]]);
 api.DialogControlFadeTransparency=fade;
 api.PlayerType=playerType;
 console.log('PASS recycled button discards non-user enabled and visible masks x100 without touching its peer');
}
// A retained image is faded out and hidden by the author after capture.
// Roll back the active fade and the no-override baseline independently.
{
 const oldType=api.DialogControlGetType,oldFade=api.DialogControlFadeTransparency;
 const shown=new Map(), id=735;
 api.DialogControlGetType=()=>api.c_triggerControlTypeImage;
 api.DialogControlFadeTransparency=(handle,pg,delay,value)=>{
  assert.equal(handle,id);
  for(const p of pg)shown.set(p,[delay,value]);
 };
 api.UMSX_DialogControlSetVisible(id,[1,2,3],false);
 api.UMSX_DialogControlSetVisible(id,[2],true);
 api.UMSX_Control("pairStart",id,true);
 stamp=100;
 api.UMSX_Fade(id,[2],4,100);
 stamp=101;
 api.UMSX_Control("pairDuring",id,true);
 for(let cycle=0;cycle<100;cycle++){
  stamp+=10;
  api.UMSX_DialogControlSetVisible(id,[1,2,3],false);
  api.UMSX_Control("pairDuring",id,false);
  assert.deepEqual(shown.get(2),[3,100]);
  assert.equal(api.UMSX_FadeValue("UMS.fade."+id+".2"),25);
  assert.deepEqual([1,2,3].map(p=>mirror[id+"visible"+p]),[false,true,false]);
  api.UMSX_Control("pairStart",id,false);
  assert.deepEqual(shown.get(2),[0,0]);
  assert(!("UMS.fade."+id+".2" in registry));
  assert.deepEqual([1,2,3].map(p=>mirror[id+"visible"+p]),[false,true,false]);
  assert.equal(registry["UMS.VerifyError"],"");
 }
 api.DialogControlGetType=oldType;
 api.DialogControlFadeTransparency=oldFade;
 console.log("PASS retained image visibility, partial fade and full-opacity rollback x100 on three seats");
}
registry['UMS.xml.721']=true;
api.DialogControlIsVisible=api.DialogControlIsEnabled=()=>assert.fail('template getter');
api.UMSX_DialogControlSetEnabled(721,[2],false);
assert.equal(api.UMSX_UIFlags(721,2),8);
assert.equal(api.UMSX_UIFlags(721,1),0);
api.UMSX_Control("Template",721,true);
assert.equal(store.Templateu1Flags,0);
api.UMSX_Control("Template",721,false);
assert.equal(registry["UMS.VerifyError"],"");
delete store.Templateu1Flags;
api.UMSX_Control("Template",721,false);
assert.match(registry["UMS.VerifyError"],/Invalid control flags Template P1/);
registry["UMS.VerifyError"]="";
console.log("PASS inherited XML flags distinguish zero and missing without template getters");
api.DialogControlIsEnabled=()=>false;
api.DialogControlIsVisible=()=>true;
api.UMSX_ApplyFlags('shop',722,2,15);
assert.match(registry['UMS.VerifyError'],/shop P2 Enabled expected 1 got 0/);
console.log('PASS default and explicit upgrade buttons, three seats, 100 A/B cycles, XML safety and failed readback');

load('ForgetControl','UMSL47_ForgetControl');
api.ums_resetControl=api.UMSL47_ForgetControl;
load('Tracked','UMSX_InitialLayout','UMSX_libNtve_gf_CreateDialogItemLabel','UMSX_libNtve_gf_CreateDialogItemButton');
api.ColorWithAlpha=(...v)=>v.join(',');
let creations=0;
Object.assign(api,{
 c_triggerControlPropertyTextWriteout:28,c_triggerControlPropertyTextWriteoutDuration:29,
 PlayerGroupAll:()=>[1,2],c_triggerControlPropertyText:1,c_triggerControlPropertyTooltip:11,
 libNtve_gf_CreateDialogItemLabel:()=>{creations++;return 301},
 libNtve_gf_CreateDialogItemButton:()=>{creations++;return 302},
 DialogControlSetPropertyAsText:(id,k,pg,v)=>{for(const p of pg)mirror[id+'caption'+k+'p'+p]=v}
});
assert.equal(api.UMSX_libNtve_gf_CreateDialogItemLabel(1,30,30,0,0,0,'','blue',false,2),301);
assert.equal(api.UMSX_libNtve_gf_CreateDialogItemButton(1,30,30,0,0,0,'hint','Buy',''),302);
assert.equal(creations,2);
{
 const oldBool=api.DialogControlSetPropertyAsBool, oldFixed=api.DialogControlSetPropertyAsFixed;
 load('Tracked','UMSX_libNtve_gf_SetDialogItemTextWriteout','UMSX_libNtve_gf_SetDialogItemTextWriteoutDuration');
 const seen=new Map();
 api.DialogControlSetPropertyAsBool=api.DialogControlSetPropertyAsFixed=(id,prop,pg,value)=>{
   for(const p of pg)seen.set([id,p,prop].join(),value);
 };
 for(let i=0;i<100;i++){
   const on=i%2===0, duration=i%4===0?0:1.75;
   api.UMSX_libNtve_gf_CreateDialogItemLabel(1,30,30,0,0,0,'hello','blue',on,duration);
   api.UMSX_Properties('typewriter','UMS.ui.301.1',301,1,[1],true);
   assert.equal(store.typewriterProp,16|67108864|(on?134217728:0));
   api.UMSX_libNtve_gf_SetDialogItemTextWriteout(309,!on,[2]);
   api.UMSX_libNtve_gf_SetDialogItemTextWriteoutDuration(309,5,[2]);
   api.UMSX_Properties('typewriter','UMS.ui.309.2',309,2,[2],false);
   assert.equal(seen.get([309,2,api.c_triggerControlPropertyTextWriteout].join()),on);
   if(on)assert.equal(seen.get([309,2,api.c_triggerControlPropertyTextWriteoutDuration].join()),duration);
   api.UMSX_Properties('roundtrip','UMS.ui.309.2',309,2,[2],true);
   assert.equal(store.roundtripProp,store.typewriterProp);
 }
 api.DialogControlSetPropertyAsBool=oldBool;
 api.DialogControlSetPropertyAsFixed=oldFixed;
 api.UMSX_libNtve_gf_CreateDialogItemLabel(1,30,30,0,0,0,'','blue',false,2);
 console.log('PASS writeout mode and optional duration across remapped labels, including zero and disabled x100');
}
assert.equal(registry['UMS.ui.301.1C'],'blue');
assert.equal(registry['UMS.ui.302.2W'],30);
for (const id of [301,302]) {
 const m='UMS.ui.'+id+'.1';
 assert.equal(registry[m+'Prop16'],id===301?'':'Buy');
 api.UMSX_Properties('caption'+id,m,id,1,[1],true);
 api.UMSX_DialogControlSetPropertyAsText(id,1,[1],'changed');
 api.UMSX_Properties('caption'+id,m,id,1,[1],false);
 assert.equal(mirror[id+'caption1p1'],id===301?'':'Buy');
}
assert.equal(registry['UMS.ui.302.2T'],'hint');
console.log('PASS initial empty label, button caption and tooltip survive later changes');
registry["UMS.VerifyError"]="";
api.UMSX_Appearance("VoteHint",302,2,[2],true);
api.UMSX_DialogControlSetPropertyAsText(302,11,[2],"later");
delete store.VoteHintT;
api.UMSX_Appearance("VoteHint",302,2,[2],false);
assert.match(registry["UMS.VerifyError"],/Missing tooltip VoteHint/);
assert.equal(mirror["302caption11p2"],"later");
registry["UMS.VerifyError"]="";
store.VoteHintT="";
api.UMSX_Appearance("VoteHint",302,2,[2],false);
assert.equal(mirror["302caption11p2"],"");
assert.equal(registry["UMS.VerifyError"],"");
console.log('PASS missing tooltip is rejected and an explicitly empty tooltip is applied');
{
 // The same frame can have a localized hint for one recipient and no
 // override for another. Both survive a seat swap and repeated preparation.
 const before=api.DialogControlGetType;
 api.DialogControlGetType=()=>api.c_triggerControlTypeImage;
 load('Tracked','UMSX_libNtve_gf_SetDialogItemTooltip');
 for(let i=0;i<100;i++){
   const id=710+i, dest=910+i, key="hintCycle"+i+"P", saved=i%2 ? "" : "Help "+i;
   api.UMSX_libNtve_gf_SetDialogItemTooltip(id,saved,[1]);
   for(const p of [1,2])api.UMSX_Appearance(key+p,id,p,[p],true);
   assert(store[key+"1HasT"]);
   assert(!store[key+"2HasT"]);
   for(let pass=0;pass<2;pass++){
     api.UMSX_libNtve_gf_SetDialogItemTooltip(dest,"future",[1,2]);
     for(const p of [1,2])api.UMSX_Appearance(key+p,dest,3-p,[3-p],false);
     assert.equal(mirror[dest+"caption11p2"],saved);
     assert.equal(mirror[dest+"caption11p1"],"");
     assert.equal(registry["UMS.ui."+dest+".2T"],saved);
     assert(!Object.hasOwn(registry,"UMS.ui."+dest+".1T"));
     assert.equal(registry["UMS.VerifyError"],"");
   }
 }
 api.DialogControlGetType=before;
 console.log("PASS image seat hints, absent vs empty, remapped IDs and repeated rollback x100");
}

load('Tracked','UMSX_LayoutParent','UMSX_RawGeometry','UMSX_DialogControlCreate','UMSX_DialogControlCreateInPanel','UMSX_DialogControlCreateInPanelFromTemplate');
load('Tracked','UMSX_Position','UMSX_DialogControlSetPosition','UMSX_DialogControlSetPositionRelative','UMSX_DialogControlSetFullDialog');
let rawCalls=0;
Object.assign(api,{
 DialogControlSetPosition:()=>{},DialogControlSetPositionRelative:()=>{},DialogControlSetFullDialog:()=>{}
});
for(const name of ['GetWidth','GetHeight','GetAnchor','GetOffsetX','GetOffsetY','GetRelativeControl','GetRelativeAnchor','IsFullDialog']){
 api['DialogControl'+name]=()=>assert.fail('read before first placement: '+name);
}
Object.assign(api,{
 DialogControlCreate:(panel,kind)=>{rawCalls++;return panel===0?-1:303},
 DialogControlCreateInPanel:(panel,kind)=>{rawCalls++;return panel===0?0:304},
 DialogControlCreateInPanelFromTemplate:(panel,kind,path)=>{rawCalls++;return panel===0?0:305}
});
for (const [ctor,id,kind] of [
 [api.UMSX_DialogControlCreate,303,api.c_triggerControlTypeButton],
 [api.UMSX_DialogControlCreateInPanel,304,api.c_triggerControlTypeLabel]
]){
 registry['UMS.xml.'+id]='OldTemplate';
 const stale='UMS.ui.'+id+'.1';
 registry[stale+'Gray']=true;
 registry[stale+'Prop']=64;
 registry[stale+'Prop64']=true;
 registry['UMS.pos.'+id+'.1']='old';
 registry['UMS.pos.'+id+'.1FullSet']=true;
 assert.equal(ctor(1,kind),id);
 for(const key of [stale+'Gray',stale+'Prop64']) assert(!(key in registry),key);
 assert(!('UMS.xml.'+id in registry));
 for(const p of [1,2]){
  const m='UMS.ui.'+id+'.'+p;
  const slot='blank'+id+'p'+p;
  const pos='UMS.pos.'+id+'.'+p;
  assert.equal(registry['UMS.ctor.'+id],1);
  for(const key of [m+'W',m+'H',pos,pos+'FullSet',pos+'F'])assert(!(key in registry),key);
  assert.equal(registry[pos+'P'],0);
  api.UMSX_DialogControlSetSize(id,[p],100*p,p===1?0:15);
  if(p===1)api.UMSX_DialogControlSetPosition(id,[p],4,-10,0);
  else api.UMSX_DialogControlSetPositionRelative(id,[p],4,90,7,-20,0);
  api.UMSX_DialogControlSetFullDialog(id,[p],p===2);
  assert.equal(registry[pos+'FullSet'],true);
  assert.equal(registry[m+'W'],100*p);
  assert.equal(registry[m+'H'],p===1?0:15);
  assert.equal(registry[pos],p===1?'4 0 -10 0':'4 7 -20 0');
  assert.equal(registry[pos+'P'],p===1?0:90);
  assert.equal(registry[pos+'F'],p===2);
  assert.equal(registry[m+'Prop16'],'');
  api.UMSX_Properties(slot,m,id,p,[p],true);
  for(let i=0;i<100;i++){
   api.UMSX_DialogControlSetPropertyAsText(id,1,[p],'Purchased '+i);
   api.UMSX_Properties(slot,m,id,p,[p],false);
   assert.equal(mirror[id+'caption1p'+p],'');
  }
 }
 assert(ctor(0,kind)<=0);
}
registry['UMS.ui.305.1Prop']=16;
registry['UMS.ui.305.1Prop16']='obsolete';
registry['UMS.ui.305.2Gray']=true;
assert.equal(api.UMSX_DialogControlCreateInPanelFromTemplate(2,api.c_triggerControlTypeLabel,'UI/Label'),305);
assert.equal(registry['UMS.xml.305'],'UI/Label');
assert(!api.UMSX_StandardControl(305));
assert(!('UMS.ui.305.1Prop16' in registry));
assert(!('UMS.ui.305.2Gray' in registry));
load('Tracked','UMSX_DialogControlHookup','UMSX_DialogControlCreateFromTemplate');
api.DialogControlHookup=api.DialogControlCreateFromTemplate=()=>305;
registry['UMS.ui.305.1Gray']=true;
assert.equal(api.UMSX_DialogControlHookup(2,1,'UI/Label'),305);
assert.equal(registry['UMS.ui.305.1Gray'],true);
assert.equal(api.UMSX_DialogControlCreateFromTemplate(2,1,'UI/Button'),305);
assert(!('UMS.ui.305.1Gray' in registry));
assert.equal(registry['UMS.xml.305'],'UI/Button');
assert.equal(api.UMSX_DialogControlCreateInPanelFromTemplate(0,1,'bad'),0);
assert(!('UMS.xml.0' in registry));
assert.equal(rawCalls,6);
console.log('PASS raw button and panel label empty caption x100 per seat, XML child exclusion, failed IDs and handle reuse');
delete store.blank303p1Prop16;
api.UMSX_DialogControlSetPropertyAsText(303,1,[1],'untouched');
api.UMSX_Properties('blank303p1','UMS.ui.303.1',303,1,[1],false);
assert.equal(registry['UMS.VerifyError'],'Missing caption blank303p1 P1');
assert.equal(mirror['303caption1p1'],'untouched');
delete registry['UMS.VerifyError'];
console.log('PASS declared missing caption fails before replacement, distinct from a saved blank');


api.ums_periodic[0]=false;
api.ums_period[0]=10;
paused=true;duration=10;remaining=0;
api.ums_timeIO(0,'expired',true);
const before=api.ums_timerOK;
const startsBeforeExpiry=starts.length;
for(let i=0;i<100;i++){
 api.ums_timeIO(0,'expired',false);
 assert.equal(remaining,0);
 assert.equal(paused,true);
}
assert.equal(api.ums_timerOK,before+100);
remaining=4;
api.ums_timeIO(0,'expired',false);
remaining=0;duration=7;
api.ums_timeIO(0,'expired',false);
assert.equal(api.ums_timerOK,before+100);
assert.equal(starts.length,startsBeforeExpiry);
paused=false;duration=10;
api.UMSX_TimerPaused=()=>true;
api.ums_timeIO(0,'inactive',true);
api.ums_timeIO(0,'inactive',false);
assert.equal(paused,false);
assert.equal(api.ums_timerOK,before+101);
paused=true;
api.ums_timeIO(0,'inactive',false);
assert.equal(api.ums_timerOK,before+101);
assert.equal(starts.length,startsBeforeExpiry);
console.log("PASS expired one-shot x100, no restart and no credit for a future interval or wrong duration");

// No timer existed in the first interval. Restoring it after a later
// periodic start must also forget its history on a second checkpoint.
const idle={};
api.ums_privateClock[0]=false;
api.ums_expiry[0]=null;
api.ums_timers[0]=null;
api.ums_periodic[0]=false;
api.ums_armed[0]=false;
api.UMSX_TimerPaused=api.TimerIsPaused;
duration=0;remaining=0;paused=false;
api.UMSX_Timer("before",idle,true);
api.UMSX_Start(idle,45,true,0);
remaining=22;
api.UMSX_Timer("later",idle,true);
api.ums_timeIO(0,"later_row",true);
for(let i=0;i<100;i++)api.UMSX_Timer("before",idle,false);
assert.equal(api.uxDormantCount,1);
api.ums_timeIO(0,"before_row",false);
api.UMSX_Timer("again",idle,true);
api.ums_timeIO(0,"again_row",true);
assert.equal(store.againKnown,false);
assert.equal(store.again_row,undefined);
assert.equal(api.UMSX_TimerGetDuration(idle),0);
assert.equal(api.UMSX_TimerGetElapsed(idle),0);
assert.equal(api.UMSX_TimerGetRemaining(idle),0);
assert.equal(api.UMSX_TimerIsPaused(idle),false);
const resetStarts=starts.length;
api.UMSX_TimerPause(idle,false);
api.UMSX_Restart(idle);
assert.equal(starts.length,resetStarts);
assert.equal(paused,true);
api.UMSX_TimerPause(idle,true);
api.UMSX_Timer("pausedIdle",idle,true);
api.UMSX_Timer("later",idle,false);
api.ums_timeIO(0,"later_row",false);
assert.equal(api.UMSX_TimerGetRemaining(idle),22);
assert.equal(api.UMSX_TimerGetDuration(idle),45);
assert.equal(api.watcher,true);
api.UMSX_Timer("pausedIdle",idle,false);
assert.equal(api.UMSX_TimerIsPaused(idle),true);
assert.equal(api.watcher,false);
api.UMSX_Start(idle,8,false,0);
assert.equal(api.UMSX_TimerGetRemaining(idle),8);
assert.equal(api.uxDormantCount,0);
assert.equal(paused,false);
console.log("PASS idle timer rollback discards a later period, repeated save, active reload and new start");

// Retiring a private countdown must leave a swapped, dormant neighbour intact.
load('Tracked','UMSX_RetirePrivateTimer');
let destroyed=0;
api.TriggerDestroy=()=>destroyed++;
const other={};
Object.assign(api,{uxCount:2,uxTimers:[idle,other],uxPeriod:[8,17],uxLoop:[false,true],
    uxClock:[0,1],uxDormant:[false,true],uxDormantCount:1,uxIdlePaused:[false,true],
    uxRestoredSlice:[0,4],ums_reg:1,ums_timers:[idle],ums_kind:['timer'],
    ums_armed:[true],ums_expiry:[123],ums_rearmVersion:[10]});
api.UMSX_RetirePrivateTimer(idle);
assert.equal(api.uxCount,1);
assert.equal(api.uxTimers[0],other);
assert.deepEqual([api.uxPeriod[0],api.uxClock[0],api.uxLoop[0],api.uxRestoredSlice[0]],[17,1,true,4]);
assert.equal(api.UMSX_TimerIsPaused(other),true);
assert.equal(api.ums_timers[0],null);
assert.equal(api.ums_expiry[0],null);
assert.equal(api.ums_armed[0],false);
assert.equal(api.ums_rearmVersion[0],11);
assert.equal(destroyed,1);
api.UMSX_RetirePrivateTimer(other);
assert.equal(api.uxDormantCount,0);
for(let n=0;n<4096;n++){
    const next={};
    api.UMSX_Start(next,12,false,0);
    api.UMSX_RetirePrivateTimer(next);
    assert.equal(api.uxCount,0);
    assert.equal(api.uxTimers[0],null);
}
console.log("PASS private countdown retirement x4096 reclaims clock slots and invalidates expiry");

// A stopped timer is different from an unused timer. Its prior period must
// not rearm on a new branch or on the second load.
const stopped={};
api.c_timeGame=0;
api.ums_timers[0]=null;
api.ums_periodic[0]=false;
api.ums_expiry[0]=null;
api.UMSX_Start(stopped,25,true,1);
load('Tracked','UMSX_libNtve_gf_StopTimer');
api.UMSX_libNtve_gf_StopTimer(stopped);
api.UMSX_Timer('stop',stopped,true);
api.ums_timeIO(0,'stopRow',true);
assert.equal(store.stopKnown,true);
assert.equal(store.stopLoop,false);
assert.equal(store.stopPeriod,0);
for(let n=0;n<100;n++){
    api.UMSX_Start(stopped,15,true,1);
    remaining=7;
    const count=starts.length;
    const ok=api.ums_timerOK;
    api.UMSX_Timer('stop',stopped,false);
    api.ums_timeIO(0,'stopRow',false);
    assert.equal(api.UMSX_TimerGetRemaining(stopped),0);
    assert.equal(api.UMSX_TimerGetElapsed(stopped),0);
    assert.equal(api.UMSX_TimerGetDuration(stopped),0);
    assert.equal(api.UMSX_TimerIsPaused(stopped),true);
    assert.equal(paused,true);
    assert.equal(starts.length,count);
    assert.equal(api.ums_timerOK,ok+1);
    api.ums_timeIO(0,'stopRow2',true);
    assert.equal(store.stopRow2,store.stopRow);
}
console.log("PASS stopped periodic clock restores x100 with zero remaining, no duplicate expiry and identical resave");

api.UMSX_Start(stopped,27,false,0);
remaining=0;paused=false;
api.UMSX_Timer('end',stopped,true);
api.ums_timeIO(0,'endRow',true);
api.UMSX_Start(stopped,43,false,0);
remaining=20;
api.UMSX_Timer('end',stopped,false);
api.ums_timeIO(0,'endRow',false);
assert.equal(api.UMSX_TimerGetDuration(stopped),27);
assert.equal(api.UMSX_TimerGetElapsed(stopped),27);
assert.equal(api.UMSX_TimerIsPaused(stopped),false);
assert.equal(api.UMSX_TimerGetRemaining(stopped),0);
api.UMSX_TimerPause(stopped,false);
assert.equal(paused,true);
api.UMSX_Restart(stopped);
assert.equal(api.UMSX_TimerGetRemaining(stopped),27);
assert.equal(paused,false);
assert.equal(api.uxExpiredCount,0);
console.log("PASS a consumed one-shot keeps its original duration, stays physically held and restarts explicitly");

// A raw image has no texture argument. The first later write must be reversible.
const prevType=api.DialogControlGetType;
let sourceSeat=0;
api.c_triggerControlPropertyBlendMode=30;
api.DialogControlSetPropertyAsInt=(id,prop,pg,value)=>{
 assert.equal(prop,30);
 assert.equal(value,(sourceSeat||pg[0])-1);
};
api.DialogControlGetPropertyAsInt=(id,prop,p)=>{
 assert.equal(prop,30);
 assert([303,304].includes(id));
 assert('UMS.ui.'+id+'.'+p+'Prop2048' in registry,'blend read before first setter');
 return (sourceSeat||p)-1;
};
api.DialogControlGetType=()=>api.c_triggerControlTypeImage;
for(const ctor of [api.UMSX_DialogControlCreate,api.UMSX_DialogControlCreateInPanel]){
 const id=ctor(1,api.c_triggerControlTypeImage);
 for(const p of [1,2]){
  assert(!('UMS.ui.'+id+'.'+p+'Prop2048' in registry));
  api.UMSX_DialogControlSetPropertyAsInt(id,30,[p],p-1);
  assert.equal(registry['UMS.ui.'+id+'.'+p+'Prop2048'],p-1);
  const key='rawImage'+id+'p'+p;
  api.UMSX_Appearance(key,id,p,[p],true);
  paints.length=0;
  api.UMSX_Appearance(key,id,p,[p],false);
  assert.equal(paints.length,0,'avoid touching unmaterialized texture');
  for(let i=0;i<100;i++){
   api.UMSX_DialogControlSetPropertyAsString(id,4,[p],'future.dds');
   paints.length=0;
   api.UMSX_Appearance(key,id,p,[p],false);
   assert.deepEqual(paints,[[id,4,[p],'']],'future image survived rollback');
   assert.equal(registry['UMS.ui.'+id+'.'+p+'Image'],'');
  }
 }
}
// A recreated destination can have a different player number and ID.
sourceSeat=1;
api.UMSX_DialogControlSetPropertyAsString(304,4,[2],'other.dds');
paints.length=0;
api.UMSX_Appearance('rawImage303p1',304,2,[2],false);
assert.deepEqual(paints,[[304,4,[2],'']]);
assert.equal(registry['UMS.ui.304.2Image'],'');
// A missing payload must never turn into a valid empty texture.
api.UMSX_DialogControlSetPropertyAsString(304,4,[2],'keep.dds');
paints.length=0;
registry["UMS.VerifyError"]="";
delete store.rawImage303p1Image;
api.UMSX_Appearance('rawImage303p1',304,2,[2],false);
assert.match(registry["UMS.VerifyError"],/Missing image rawImage303p1 P2/);
assert.equal(paints.length,0);
assert.equal(registry['UMS.ui.304.2Image'],'keep.dds');
registry["UMS.VerifyError"]="";
store.rawImage303p1Image="";
console.log('PASS missing image is rejected before painting the destination');
// A template can have inherited art. Never assume that slot is empty.
assert.equal(api.UMSX_DialogControlCreateInPanelFromTemplate(2,api.c_triggerControlTypeImage,'UI/Art'),305);
assert(!('UMS.ui.305.1Image' in registry));
api.UMSX_Appearance('xmlImage',305,1,[1],true);
assert(!store.xmlImageHasImage);
api.DialogControlGetType=prevType;
console.log('PASS raw and nested blank image rollback x100 per seat without probing property 4');
