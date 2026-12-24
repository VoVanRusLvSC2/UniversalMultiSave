// Exercise the actual player loop with sparse zero levels, seat remapping and
// repeat purchases. Optional inventory input contains IDs, never executable code.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const audit=process.argv[2] && JSON.parse(fs.readFileSync(process.argv[2],'utf8'));
const ids=audit ? [...new Set([...Object.values(audit.maps),...(audit.installed?[audit.installed]:[])].flatMap(row=>row.upgradeIds))] :
  Array.from({length:128},(_,i)=>'Tech'+i);
assert(ids.length>0 && ids.every(id=>typeof id==='string' && id.length>0));
assert.equal(ids.length,new Set(ids).size);
const code=fs.readFileSync('mod/World.galaxy','utf8')
  .match(/void ums_players\(bool save\) \{[^]*?\n\}/)[0]
  .replace('void ums_players(bool save)','function ums_players(save)')
  .replace(/^    (int|string) /gm,'    let ');
const bank=new Map(), levels=new Map(), wallet=new Map();
const key=(p,id)=>p+'_'+id;
const identity=[0,1,2,3], moved=[0,3,1,2];
const errors=[];
let reject=false;
const api={
 c_maxPlayers:4,c_playerStatusActive:1,c_playerTypeComputer:3,
 c_gameCatalogUpgrade:1,c_techCountCompleteOnly:0,c_allianceIdPower:1,
 c_playerPropSuppliesLimit:6,c_playerPropOperSetTo:1,
 ums_shared:[],ums_dest:identity,ums_human:()=>false,PlayerType:()=>1,PlayerStatus:()=>1,
 ums_put:(k,v)=>bank.set(k,v),ums_get:k=>bank.get(k)??'',ums_int:k=>Number(bank.get(k)??0),
 ums_fix:String,ums_num:String,ums_real:Number,ums_i:(s,i)=>Number(s.split(' ')[i-1]),
 PlayerGetPropertyFixed:(p,j)=>wallet.get(key(p,j)),
 PlayerModifyPropertyFixed:(p,j,op,v)=>wallet.set(key(p,j),v),
 PlayerGetPropertyInt:()=>200,PlayerModifyPropertyInt:()=>{},
 PlayerGetAlliance:()=>false,PlayerSetAlliance:()=>{},
 CatalogEntryCount:()=>ids.length+1,
 CatalogEntryGet:(_,i)=>i===1?'Default':ids[i-2],
 CatalogEntryIsDefault:(_,id)=>id==='Default',
 TechTreeUpgradeCount:(p,id)=>levels.get(key(p,id))??0,
 TechTreeUpgradeAddLevel:(p,id,n)=>{
   if (!reject) levels.set(key(p,id),api.TechTreeUpgradeCount(p,id)+n);
 },
 UMSX_Mismatch:(id,p,prop,want,got)=>{if(want!==got)errors.push([id,p,prop,want,got]);}
};
vm.runInNewContext(code,api);
for(let p=1;p<=3;p++){
 for(let j=0;j<4;j++)wallet.set(key(p,j),100*p+j+0.25);
 ids.forEach((id,i)=>levels.set(key(p,id),(i+p)%4));
}
api.ums_players(true);
if(ids.length>1) assert(!bank.has('up3_'+ids[1]));
api.ums_dest=moved;
for(let pass=0;pass<100;pass++){
 levels.clear();wallet.clear();
 for(let p=1;p<=3;p++)for(const id of ids)levels.set(key(p,id),pass%4);
 api.ums_players(false);
 assert.deepEqual(errors,[]);
 for(let p=1;p<=3;p++){
   for(let j=0;j<4;j++)assert.equal(wallet.get(key(moved[p],j)),100*p+j+0.25);
   ids.forEach((id,i)=>{
     const saved=(i+p)%4;
     assert.equal(api.TechTreeUpgradeCount(moved[p],id),saved);
     api.TechTreeUpgradeAddLevel(moved[p],id,1);
     assert.equal(api.TechTreeUpgradeCount(moved[p],id),saved+1);
   });
 }
}
reject=true;
api.ums_players(false);
assert.equal(errors.length,ids.length*3);
console.log('PASS',ids.length,'upgrade IDs x3 seats x100 restores, zero levels, repurchase, resources and rejected writes');

// The same technology may belong to a dormant script slot and neutral.
// Neither recipient should become an active seat. Legacy banks lack these rows.
reject=false;
api.PlayerStatus=p=>p===2?0:1;
api.ums_dest=identity;
for (const initial of [0,2]) {
  bank.clear();levels.clear();wallet.clear();
  for (const p of [0,2])levels.set(key(p,ids[0]),initial);
  api.ums_players(true);
  for (const p of [0,2]){
    assert(!bank.has('active'+p));
    levels.set(key(p,ids[0]),3);
  }
  api.ums_players(false);
  for (const p of [0,2])assert.equal(api.TechTreeUpgradeCount(p,ids[0]),initial);
  bank.delete('upSeats');
  for (const p of [0,2])levels.set(key(p,ids[0]),3);
  api.ums_players(false);
  for (const p of [0,2])assert.equal(api.TechTreeUpgradeCount(p,ids[0]),3);
}
console.log('PASS dormant and neutral upgrade owners, sparse reset and legacy absence');

// Exercise the high bit, including the all-zero mask distinct from old banks.
api.c_maxPlayers=16;
api.ums_dest=Array.from({length:16},(_,p)=>p);
api.PlayerStatus=()=>0;
for (const initial of [0,1]) {
  bank.clear();levels.clear();errors.length=0;
  let visits=0;
  api.CatalogEntryGet=(_,i)=>{visits++;return i===1?'Default':ids[i-2]};
  for(let p=0;p<16;p++)levels.set(key(p,ids[0]),initial);
  api.ums_players(true);
  assert.equal(visits,ids.length+1);
  assert.equal(bank.get("upSeats"),initial?"65536":"1");
  for(let p=0;p<16;p++)levels.set(key(p,ids[0]),2);
  api.ums_players(false);
  assert.equal(visits,2*(ids.length+1));
  assert.deepEqual(errors,[]);
  for(let p=0;p<16;p++)assert.equal(api.TechTreeUpgradeCount(p,ids[0]),initial);
}
console.log("PASS all 16 owners including high bit, one catalog traversal per transfer");
