import fs from 'node:fs';
import vm from 'node:vm';
import {bankFixture} from './bank-fixture.mjs';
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
 ums_rearmVersion:[0],ums_expiry:[1],TriggerEnable(){},EventTimer:()=>1,ums_epoch:1,ums_reg:1,ums_kind:['timer'],ums_timers:[1],ums_privateClock:[],ums_armed:[true],ums_period:[60],
 ums_clockType:[0],Wait(){},c_timeReal:1,TimerIsPaused:()=>false,TimerGetRemaining:()=>0,TimerStart:(...a)=>hits.push(a)
};
for(const [file,names] of [['Core',['ums_packUnit','ums_unitField','ums_record']],['Advanced',['ums_retryFlights']],['Registry',['ums_expire']]]){
 const code=fs.readFileSync('mod/'+file+'.galaxy','utf8');
 for(const name of names){
  const start=code.indexOf(' '+name+'(');
  const fn=code.slice(start,code.indexOf('\n}',start)+2).replace(/^ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')').replace(/^    (int|unit|point|bool|string|timer) /gm,'    let ');
  vm.runInNewContext(fn.replace(/(\(FixedToInt\(PointGet[XY]\(edge\)\)\+\w+-1\)\/\w+|\(\w+\+29\)\/30)/g,"Math.trunc($1)").replaceAll('row/4','Math.trunc(row/4)').replaceAll('x/30','Math.trunc(x/30)'),api);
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
 const code=fs.readFileSync('mod/'+file+'.galaxy','utf8');
 const start=code.indexOf(' '+name+'(');
 const fn=code.slice(start,code.indexOf('\n}',start)+2).replace(/^ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')').replace(/^    (int|unit|point|bool|string|timer|fixed|abilcmd|order) /gm,'    let ');
 vm.runInNewContext(fn.replace(/(\(FixedToInt\(PointGet[XY]\(edge\)\)\+\w+-1\)\/\w+|\(\w+\+29\)\/30)/g,"Math.trunc($1)").replaceAll('row/4','Math.trunc(row/4)').replaceAll('x/30','Math.trunc(x/30)'),api);
}
for(const fn of ['ums_sharedCost','ums_pair','ums_abilityState','ums_costs'])use('Advanced',fn);
api.ums_costs(1,'1',true);costs.fill(9);
for(let pass=0;pass<20;pass++){api.ums_costPass++;api.ums_costs(1,'1',false);}
assert.deepEqual(costs,[15,3,7,2,1,3,5]);assert.equal(api.ums_verified,20);
const areas=[];
Object.assign(api,{VisIsEnabled:()=>true,VisEnable(){},c_visTypeMask:0,c_visTypeFog:1,ums_bit:v=>v?"1":"0",ums_fogFill:[0,0,0],ums_track:true,ums_reader:1,ums_cursor:0,ums_cell:4,ums_width:60,ums_height:2,ums_chunks:2,ums_bits:[[],[1,2,0,0],[4,0,0,0]],
 ums_scanned:[false,true,false],ums_dest:[0,2,1],ums_human:()=>true,c_maxPlayers:3,ums_int:k=>Number(state[k]??0),
 RegionEntireMap:()=>null,RegionRect:(...a)=>a,IntToFixed:x=>x,VisExploreArea:(...a)=>areas.push(a)});
use('Fog','ums_fogIO');
api.ums_fogIO(true);api.ums_fogIO(false);
assert.deepEqual(api.ums_bits[2],[1,2,0,0]);
assert.deepEqual(areas,[[2,null,false,false],[2,[0,0,4,4],true,false],[2,[124,0,128,4],true,false],[1,null,false,false],[1,[8,0,12,4],true,false]]);
assert.deepEqual(api.ums_bits[1],[4,0,0,0]);
api.ums_cell=8;api.ums_fogIO(false);assert.equal(areas.length,5);
console.log('PASS 20 cooldown and charge restores, sparse grid, remapping, incomplete and incompatible fog');



// A map can change its sampling resolution between save and restore.
// Validate the source grid before changing any live state, including in
// a new session where the reader is assigned to another player.
Object.assign(api,{
  RegionGetBoundsMax:()=>[239,7],FixedToInt:Math.trunc,
  PointGetX:p=>p[0],PointGetY:p=>p[1],c_fillTypeUnexplored:3,
  ums_cell:4,ums_reader:1,ums_cursor:117
});
for(const name of ["ums_grid","ums_checkFog","ums_resumeFog"])use("Fog",name);
// ums_capture starts with a cleared bank section. Zero words are sparse.
for (const k of Object.keys(state)) delete state[k];
state.user1=state.user2="1";
api.ums_fogIO(true);
assert.equal(api.ums_checkFog(),true);
assert.equal(state.fogScan,"1 117");
const {record:fogBank,env:bankReader}=bankFixture();
Object.assign(state,fogBank);
Object.assign(bankReader,{c_maxPlayers:3,ums_checkFog:api.ums_checkFog,
  ums_src:state,ums_get:api.ums_get,ums_int:api.ums_int,UMSX_TotalKeyCount:()=>Object.keys(state).length});
for (const saving of [true,false]){
  bankReader.ums_saving=saving;
  assert.equal(bankReader.ums_valid(!saving),true);
  delete state.fog1_ok;
  assert.equal(bankReader.ums_valid(!saving),false);
  state.fog1_ok="1";
}
for(const [k,v] of [
  ["grid",""],["grid","4 60 3"],["grid","0 60 2"],["grid","4 60 2 x"],
  ["fogModes","0"],["fogModes","5"],["fogModes",""],["fogScan","1 120"],
  ["fogScan","3 0"],["fogScan","1 -1"],["fogScan","2 03"],
  ["fog2_ok",""],["fog1_fill","5"],["fog1_fill",""]
]){
  const original=state[k];
  state[k]=v;
  assert.equal(api.ums_checkFog(),false,k+"="+v);
  state[k]=original;
}
assert.equal(areas.length,5);
const correct=api.ums_bits.map(a=>[...a]);
for(let pass=0;pass<100;pass++){
  api.ums_cell=8;api.ums_grid();
  api.ums_bits[1][0]=42;
  assert.equal(api.ums_checkFog(),true);
  api.ums_resumeFog();
  assert.deepEqual([api.ums_cell,api.ums_width,api.ums_height,api.ums_chunks],[4,60,2,2]);
  assert.deepEqual([api.ums_reader,api.ums_cursor],[2,117]);
  areas.length=0; api.ums_fogIO(false);
  assert.deepEqual(api.ums_bits,[[],correct[2],correct[1]]);
  assert.equal(areas.length,5);
}
delete state.fogScan;
api.ums_resumeFog();
assert.deepEqual([api.ums_reader,api.ums_cursor],[1,0]);
assert.equal(api.ums_checkFog(),true);
console.log("PASS preflight, cross-resolution rollback x100, remapped scan and legacy restart");

// A legacy movie exposed the whole 62 x 64 grid, including a partial last word.
const modes=[true,true], fills=[];
Object.assign(api,{ums_cell:4,ums_width:62,ums_height:64,ums_chunks:3,ums_unknown:0,
 VisEnable:(t,on)=>modes[t]=on,VisIsEnabled:t=>modes[t],VisFillArea:(...a)=>fills.push(a),c_fillTypeHidden:0,
 ums_holdActive:false,ums_customClock:false,ums_busy:false,UMS_IsOpen:()=>true,ums_reader:1,ums_cursor:0,
 UMSX_InMovie:()=>false,VisIsVisibleForPlayer:()=>{throw Error('sampled a cinematic')}});
state.grid='4 62 64';delete state.fogModes;
for(let i=0;i<192;i++)state['fog1_'+i]=String(i%3===2?3:1073741823);
api.ums_fogIO(false);
assert.equal(api.ums_unknown,1);
assert.deepEqual(fills,[[2,null,0,false]]);
assert.ok(api.ums_bits[2].every(v=>v===0));
use('Fog','ums_tick');
for(const t of [0,1]){modes[t]=false;api.ums_tick(false,true);modes[t]=true;}
api.UMSX_InMovie=()=>true;api.ums_tick(false,true);
assert.equal(api.ums_cursor,0);
state.fogModes='4';modes.fill(false);api.ums_fogIO(false);
assert.deepEqual(modes,[true,true]);
assert.equal(api.ums_bits[2][191],3);
assert.equal(api.ums_unknown,1);
console.log('PASS cinematic sampling excluded, legacy grid cleared, new full exploration retained');

// Explore the map, hide two cells across the 30-bit word boundary, save,
// explore them again, and roll back into the other player's seat.
const world={}, strip={};
Object.assign(api,{
 ums_width:32,ums_height:1,ums_chunks:2,ums_bits:[[],[0,0],[0,0]],ums_fogFill:[0,0,0],
 c_fillTypeFogged:0,c_fillTypeHidden:2,RegionEntireMap:()=>world,
 RegionGetBoundsMin:()=>[116,0],RegionGetBoundsMax:()=>[124,4],
 FixedToInt:Math.trunc,Point:(x,y)=>[x,y],PointGetX:p=>p[0],PointGetY:p=>p[1],
 RegionContainsPoint:(r,p)=>r===strip&&p[0]>=116&&p[0]<124
});
use('Fog','ums_forgetSight');
api.libA55E0401_gf_GuiForgetSight=api.ums_forgetSight;
use('VisualState','UMSX_VisExploreArea');
for(const k of Object.keys(state)) delete state[k];
api.UMSX_VisExploreArea(1,world,true,false);
api.UMSX_VisExploreArea(1,strip,false,false);
api.ums_fogIO(true);
for(let pass=0;pass<100;pass++){
 api.UMSX_VisExploreArea(2,world,true,false);
 areas.length=0;
 api.ums_fogIO(false);
 assert.deepEqual(api.ums_bits[2],[(1<<29)-1,2]);
 assert.deepEqual(api.ums_bits[1],[0,0]);
 assert.deepEqual(areas.filter(a=>a[0]===2),[
  [2,world,false,false],[2,[0,0,116,4],true,false],[2,[124,0,128,4],true,false]
 ]);
 api.UMSX_VisExploreArea(2,strip,true,false);
 assert.deepEqual(api.ums_bits[2],[(1<<30)-1,3]);
}
console.log('PASS explicit region exploration x100 across words, seat remap and repeat action');
