import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const state={},cache={},hits=[];
const api={
 ums_num:String,ums_size:806,ums_number:Number,ums_unitPage:"",ums_dictSize:0,ums_put:(k,v)=>state[k]=v,ums_get:k=>state[k]??'',
 DataTableSetInt:(_,k,v)=>cache[k]=v,DataTableGetInt:(_,k)=>cache[k],DataTableValueExists:(_,k)=>k in cache,
 StringFind:(s,v)=>s.indexOf(v)+1,StringLength:s=>s.length,StringWord:(s,i)=>s.split(' ')[i-1]??'',StringSub:(s,i,j)=>s.slice(i-1,j),
 ums_precision:1,ums_reverting:false,ums_replayed:[],UMS_MissileCount:()=>3,
 UMS_MissileEffect:i=>['','launch','area','spawn'][i],UMS_MissileCaster:()=>1,UMS_MissileGoal:()=>1,
 UnitIsAlive:Boolean,UnitGetOwner:()=>1,c_gameCatalogEffect:1,CatalogEntryIsValid:()=>true,
 CatalogEntryScope:(_,id)=>id==='spawn'?'CEffectCreateUnit':id.startsWith('hit')?'CEffectDamage':'CEffectLaunchMissile',
 CatalogFieldValueGet:(_,id,k)=>k==='LaunchEffect'?'':'hit'+id,CatalogFieldValueCount:(_,id)=>id==='hitarea'?1:0,
 ums_ref:()=>null,ums_int:()=>0,UnitValidateEffectPoint:()=>0,UnitCreateEffectPoint:(_,id)=>hits.push(id),
 EventTimer:()=>1,ums_epoch:1,ums_reg:1,ums_kind:['timer'],ums_timers:[1],ums_armed:[true],ums_period:[60],
 ums_clockType:[0],Wait(){},c_timeReal:1,TimerIsPaused:()=>false,TimerGetRemaining:()=>0,TimerStart:(...a)=>hits.push(a)
};
for(const [file,names] of [['Core',['ums_packUnit','ums_unitField','ums_record']],['Advanced',['ums_retryFlights']],['Registry',['ums_expire']]]){
 const code=fs.readFileSync(file+'.galaxy','utf8');
 for(const name of names){
  const start=code.indexOf(' '+name+'(');
  const fn=code.slice(start,code.indexOf('\n}',start)+2).replace(/^ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')').replace(/^    (int|unit|point|bool|string|timer) /gm,'    let ');
  vm.runInNewContext(fn.replaceAll('row/4','Math.trunc(row/4)').replaceAll('x/30','Math.trunc(x/30)'),api);
 }
}
for(const size of [500,1000,2000,4000,9000]){
 api.ums_dictSize=0;api.ums_size=size;
 const row=i=>'ExampleUnit'+(i%37)+' 2 1.125 4.0 0 0 0 90';
 for(let i=1;i<=size;i++)api.ums_packUnit(String(i),row(i)+'|object|combat|0|0');
 for(let pass=0;pass<20;pass++)for(let i=1;i<=size;i++)assert.equal(api.ums_record(String(i)),row(i));
 assert.equal(api.ums_dictSize,37);console.log('PASS dictionary round trip x20',size);
}
delete state.type1;assert.equal(api.ums_record('1'),'');
api.ums_retryFlights();api.ums_retryFlights();assert.deepEqual(hits,['launch']);
api.ums_precision=0;api.ums_replayed=[];api.ums_retryFlights();assert.equal(hits.length,1);
api.ums_expire(false,true);api.ums_expire(false,true);assert.deepEqual(hits[1],[1,60,true,0]);assert.equal(hits.length,2);
api.ums_armed[0]=true;api.TimerGetRemaining=()=>25;api.ums_expire(false,true);assert.equal(hits.length,2);
console.log('PASS missing type, effect filtering, no duplicate hit, periodic rearm, map override');
const costs=[15,3,7,2,1,3,5];
Object.assign(api,{
 ums_links:()=> 'cd charge',UnitAbilityCount:()=>1,UnitAbilityGet:()=> 'Ability',
 c_gameCatalogAbil:0,ums_fix:String,ums_f:(s,n)=>+s.split(' ')[n-1],
 ums_abilities:0,ums_verified:0,ums_levels:0,ums_levelsOK:0,
 ums_record:()=>"ExampleUnit 1",ums_costPass:1,ums_unverified:0,ums_bit:Number,ums_sessionKey:String,ums_real:x=>Number(x||0),
 ums_i:(s,n)=>+s.split(' ')[n-1],UnitAbilityGetLevel:()=>0,UnitAbilityCheck:()=>true,
 CatalogFieldExists:()=>false,AbilityCommand:(id,index)=>[id,index],c_cmdStateCanAutoCast:4,
 UnitCheckAbilCmdState:()=>false,UnitAbilityGetChargeRegenFull:()=>0
});
for(const [i,[scope,field]] of [['UnitAbility','Cooldown'],['Unit','Cooldown'],['Player','Cooldown'],['UnitAbility','ChargeUsed'],['Unit','ChargeUsed'],['Player','ChargeUsed'],['UnitAbility','ChargeRegen']].entries()){
 api[scope+'Get'+field]=()=>costs[i];
 api[scope+'Add'+field+(i===6?'Remaining':'')]=(...args)=>costs[i]+=args.at(-1);
}
function use(file,name){
 const code=fs.readFileSync(file+'.galaxy','utf8');
 const start=code.indexOf(' '+name+'(');
 const fn=code.slice(start,code.indexOf('\n}',start)+2).replace(/^ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')').replace(/^    (int|unit|point|bool|string|timer|fixed|abilcmd|order) /gm,'    let ');
 vm.runInNewContext(fn.replaceAll('row/4','Math.trunc(row/4)').replaceAll('x/30','Math.trunc(x/30)'),api);
}
for(const fn of ['ums_sharedCost','ums_pair','ums_abilityState','ums_costs'])use('Advanced',fn);
api.ums_costs(1,'1',true);costs.fill(9);
for(let pass=0;pass<20;pass++){api.ums_costPass++;api.ums_costs(1,'1',false);}
assert.deepEqual(costs,[15,3,7,2,1,3,5]);assert.equal(api.ums_verified,20);
const areas=[];
Object.assign(api,{ums_fogFill:[0,0,0],ums_track:true,ums_cell:4,ums_width:60,ums_height:2,ums_chunks:2,ums_bits:[[],[1,2,0,0],[4,0,0,0]],
 ums_scanned:[false,true,false],ums_dest:[0,2,1],ums_human:()=>true,c_maxPlayers:3,ums_int:k=>Number(state[k]??0),
 RegionEntireMap:()=>null,RegionRect:(...a)=>a,IntToFixed:x=>x,VisExploreArea:(...a)=>areas.push(a)});
use('Fog','ums_fogIO');
api.ums_fogIO(true);api.ums_fogIO(false);
assert.deepEqual(api.ums_bits[2],[1,2,0,0]);
assert.deepEqual(areas,[[2,null,false,false],[2,[0,0,4,4],true,false],[2,[124,0,128,4],true,false]]);
api.ums_cell=8;api.ums_fogIO(false);assert.equal(areas.length,3);
console.log('PASS 20 cooldown and charge restores, sparse grid, remapping, incomplete and incompatible fog');

