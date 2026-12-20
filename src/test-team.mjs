// Execute the actual roster resolver and candidate walker against preloaded copies.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const src=fs.readFileSync('Bank.galaxy','utf8');
let live={},cpu=0;
const grants=[];
const banks=Array.from({length:32},()=>({}));
const api={ums_fire(){},DataTableSetString:(_,k,v)=>api[k]=v,DataTableGetString:(_,k)=>api[k],
 c_maxPlayers:16,c_playerStatusActive:1,c_allianceIdPassive:0,c_allianceIdControl:2,
 ums_src:{},ums_sec:'S',ums_banks:banks,ums_policy:2,ums_map:'Test',ums_version:1,
 ums_dest:[0],ums_route:[0],ums_shared:[],ums_originalControl:[],PlayerGetAlliance:(p,a,q)=>q===1,ums_absentId:[],
 ums_num:String,ums_number:Number,ums_section:()=> 'S',
 ums_get:k=>api.ums_src[api.ums_sec]?.[k]??'',ums_int:k=>Number(api.ums_get(k)),
 ums_human:p=>!!live[p],PlayerHandle:p=>live[p]==='offline'?'':live[p],
 PlayerStatus:p=>live[p]||p===cpu?1:0,PlayerName:p=>live[p],
 PlayerSetAlliance:(...args)=>grants.push(args),StringToText:String,
 ums_i:(s,i)=>Number(s.split(' ')[i-1]),
 BankValueGetAsString:(b,s,k)=>b[s]?.[k]??'',UMSX_BankValueGetAsText:(b,s,k)=>b[s]?.[k]??'',
 BankSectionExists:(b,s)=>!!b[s],BankKeyExists:(b,s,k)=>k in b[s],BankKeyCount:(b,s)=>Object.keys(b[s]).length,
 ums_valid:()=>api.ums_get('Check')==='ok'
};
for(const name of ['ums_header','ums_best','ums_seat','ums_teamMask','ums_mutual','ums_match','ums_preview','ums_choose','ums_commitRoute','ums_shareSeats']){
 const m=src.match(new RegExp('^(?:bool|void|int) '+name+'\\(([^)]*)\\) (\\{[^]*?^\\})','m'));
 vm.runInNewContext('function '+name+'('+m[1].replace(/\w+ (\w+)/g,'$1')+') '+m[2].replace(/^    (int|string|bool|bank) /gm,'    let '),api);
}
function copy(rev,roster,shared=0){
 const s={rev,map:'Test',format:'10',version:'1',stage:'1',stamp:1,count:'1',Check:'ok',users:Object.keys(roster).length};
 for(const p of Object.keys(roster).map(Number)){
  s['active'+p]='1';s['user'+p]='1';s['id'+p]=roster[p];
  // Enemy slot 3 has only a one-way alliance with slot 4.
  s['ally'+p+'_']=Array.from({length:15},(_,i)=>p!==3&&i!==p-1?1:0).join(' ');
 }
 if(shared){delete s['user'+shared];s['shared'+shared]=1;s.users--}
 s.Ready=Object.keys(s).length+1;
 return s;
}
const old={1:'A',2:'B',3:'C',4:'D'};
live={1:'B',2:'A',3:'C'};
banks[1].S=copy(3,{1:'A',2:'B',4:'D'});
banks[2].S=copy(2,old);
banks[2].S.Check='bad';
banks[19].S=copy(1,old);
assert.equal(api.ums_preview(1),2);
assert.equal(api.ums_dest[1],undefined);
assert(api.ums_choose(1));assert.equal(api.ums_fallbacks,2);
assert.equal(api.ums_src,banks[19]);
assert(api.ums_changed);api.ums_commitRoute();
assert.deepEqual(api.ums_dest.slice(1,5),[2,1,3,4]);
assert.equal(api.ums_shared[4],true);
assert.equal(api.ums_absentId[4],'D');
api.ums_shareSeats();
assert.deepEqual(grants,[[4,2,2,true],[4,2,1,true],[4,2,3,false]]);
assert.equal(api.ums_originalControl[4],2);
// Snapshot the reduced roster through the real player loop, including a dormant wallet.
const playerCode=fs.readFileSync('World.galaxy','utf8').match(/void ums_players\(bool save\) \{[^]*?\n\}/)[0];
vm.runInNewContext(playerCode.replace('void ums_players(bool save)','function ums_players(save)')
    .replace(/^    (int|string) /gm,'    let '),api);
const restored={};
Object.assign(api,{
  c_gameCatalogUpgrade:1,c_playerTypeComputer:3,PlayerType:p=>live[p]?1:0,c_allianceIdPower:10,CatalogEntryCount:()=>0,
  UMSX_BankValueSetFromText:(b,s,k,v)=>b[s][k]=v,ums_put:(k,v)=>api.ums_src.S[k]=v,
  c_playerPropSuppliesLimit:6,ums_real:Number,ums_fix:String,PlayerGetPropertyFixed:(p,j)=>100*p+j,
  PlayerModifyPropertyFixed:(p,j,op,v)=>restored[p+'_'+j]=v,
  PlayerGetPropertyInt:(p,j)=>100*p+j,
  PlayerModifyPropertyInt:(p,j,op,v)=>restored[p+'_'+j]=v,c_playerPropOperSetTo:1,
  PlayerGetAlliance:(p,a,j)=>a===0?p!==3:a===2&&p===4&&j!==3
});
api.ums_src={S:{users:3}};
api.ums_players(true);
assert.equal(api.ums_get('shared4'),'1');assert.equal(api.ums_get('id4'),'D');
assert.equal(api.ums_int('res4_0'),400);
assert.equal(api.ums_i(api.ums_get('ally4_'),1)&4,4);
assert.equal(api.ums_i(api.ums_get('ally4_'),2)&4,0);
assert(api.ums_match());assert(!api.ums_changed);
api.ums_commitRoute();api.PlayerSetAlliance=()=>{};
api.ums_players(false);
assert.equal(restored['4_0'],400);assert.equal(restored['4_1'],401);
cpu=4;assert(!api.ums_choose(1));cpu=0;
api.ums_policy=0;assert(!api.ums_choose(1));
banks[3].S=copy(0,old,4);
assert(api.ums_choose(1));assert(!api.ums_changed);
live=old;assert(api.ums_choose(1));assert.equal(api.ums_src,banks[19]);
live={...old,4:'E'};assert(!api.ums_choose(1));
api.ums_policy=1;assert(api.ums_choose(1));assert(api.ums_changed);
api.ums_commitRoute();assert.equal(api.ums_lastShared,0);
live={3:'C'};assert(!api.ums_choose(1));
live={1:'offline',2:'offline',3:'offline'};
banks[1].S=copy(8,{1:'',2:'',3:'',4:''});
assert(api.ums_choose(1));api.ums_commitRoute();
assert.deepEqual(api.ums_dest.slice(1,5),[1,2,3,4]);
console.log('PASS 4 to 3, account swap, alliance direction, AI conflict, strict fallback, shared resave, replacement and offline slots');
