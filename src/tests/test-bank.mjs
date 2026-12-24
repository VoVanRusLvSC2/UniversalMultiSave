import {trackedSource} from "./tracked-source.mjs";
// Exercise format 12 unit records using the actual Galaxy readers.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const core=fs.readFileSync('mod/Core.galaxy','utf8');
const bank=fs.readFileSync('mod/Bank.galaxy','utf8');
const db={},dict={};
const api={ums_profile(){},ums_fire(){},DataTableSetString:(_,k,v)=>api[k]=v,DataTableGetString:(_,k)=>api[k],ums_backup:false,ums_payload:Array(8).fill(0),ums_bucket:0,
 ums_num:String,ums_size:806,ums_number:Number,ums_unitPage:"",ums_dictSize:0,ums_src:db,ums_sec:'work',ums_writeFailed:false,
 StringWord:(s,i)=>s.split(' ')[i-1]??'',StringLength:s=>s.length,
 StringFind:(s,v)=>s.indexOf(v)+1,StringSub:(s,a,b)=>s.slice(a-1,b),
 DataTableValueExists:(_,k)=>k in dict,DataTableSetInt:(_,k,v)=>dict[k]=v,
 DataTableGetInt:(_,k)=>dict[k],UMSX_BankKeyExists:(b,s,k)=>k in b[s],
 BankValueGetAsString:(b,s,k)=>b[s]?.[k]??'',
 BankValueSetFromString:(b,s,k,v)=>{if(Object.keys(b[s]??{}).length<(b.limit??4096))(b[s]??={})[k]=v},
 BankSectionExists:(b,s)=>s in b,BankSectionRemove:(b,s)=>delete b[s],
 BankKeyExists:(b,s,k)=>k in b[s], BankKeyCount:(b,s)=>Object.keys(b[s]??{}).length,UMSX_BankKeyCount:(b,s)=>Object.keys(b[s]??{}).length,BankKeyName:(b,s,i)=>Object.keys(b[s])[i],
 BankValueSetFromInt(){},Wait(){},c_timeReal:1
};
db.work={};
const tracked=trackedSource;
const parts=new Map();
Object.assign(api,{uxPageLimit:10000,BankSectionCount:b=>Object.keys(b).length,BankSectionName:(b,i)=>Object.keys(b)[i],uxPage:0,uxBytes:0,uxFull:false,UMSX_Full:()=>api.uxFull,IntToString:String,StringToInt:Number,
 UMSX_Part:(root,n)=>{
    if(!n)return root;
    if(!parts.has(root))parts.set(root,[]);
    return parts.get(root)[n]??={};
 },BankKeyExists:(b,s,k)=>k in (b[s]??{})});
for(const match of tracked.matchAll(/^(?:bool|void|bank|int) (UMSX_(?:TotalKeyCount|PageLimit|BeginParts|ClearParts|Pages|FindPart|WritePart|NextPart|Spill))\(([^)]*)\) (\{[^]*?^\})/gm)){
 vm.runInNewContext('function '+match[1]+'('+match[2].replace(/\w+ (\w+)/g,'$1')+') '+match[3].replace(/^    (int|string|bank|bool) /gm,'    let '),api);
}
for(const [src,fn] of [[core,'ums_get'],[core,'ums_put'],[core,'ums_packUnit'],[core,'ums_unitField'],[core,'ums_record'],[bank,'ums_copyPart'],[bank,'ums_copy']]){
 const start=src.indexOf(' '+fn+'(',src.search(new RegExp('^(string|void|bool) '+fn+'\\(','m')));
 const code=src.slice(start,src.indexOf('\n}',start)+2)
    .replace(/^ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1') +')')
    .replace('bank[16] destinations;', 'let destinations=[];')
    .replace(/^    (int|bool|string|bank|text) /gm,'    let ');
 vm.runInNewContext(code.replaceAll('row/4','Math.trunc(row/4)'),api);
}
const filename=core.match(/^string ums_bankFile\([^]*?^}/m)[0]
 .replace('string ums_bankFile(string mapId,string suffix)','function ums_bankFile(mapId,suffix)')
 .replace(/^    (int|string) /gm,'    let ');
vm.runInNewContext(filename,api);
assert.equal(api.ums_bankFile('KSP3_71_E22','A'),'UMS12KSP30X710XE22A');
assert.equal(api.ums_bankFile('KSP3_71_E22','B'),'UMS12KSP30X710XE22B');
const ids=['Alpha','Beta','Map_1','Map0X1','A__','0X0X','A0X0X','KSP3_71_E22'];
assert.equal(new Set(ids.flatMap(n=>['A','B'].map(b=>api.ums_bankFile(n,b)))).size,2*ids.length);
console.log('PASS isolated file pairs and escaped 0X map IDs');
const base='Marine 1 4 5 0 0 0 45 0 0 0 0 0 0 0 -1 45 0 0';
const detail='39 0 0 0 0 0 0 0';
// Exercise the real record packer, independent of SC2's disk and network limits.
for(const n of [500,1000,2000,4000,9000]){
 api.UMSX_BeginParts(db,"stress"+n,false);
 api.ums_size=n;
 api.ums_sec='stress'+n; db[api.ums_sec]={};
 for(let i=1;i<=n;i++)api.ums_packUnit(String(i),base+'|'+i+' Marine_1_4 5|'+detail+'|0|0');
 for(let i=1;i<=n;i++)assert.equal(api.ums_unitField(String(i),1),i+' Marine_1_4 5');
 assert.equal(api.ums_writeFailed,false);
 console.log('PASS simulated record roundtrip',n);
}
api.UMSX_BeginParts(db,'work',false);
api.ums_sec='work';api.ums_size=806;
for(let i=1;i<=806;i++){
 api.ums_packUnit(String(i),base+'|'+i+' Marine_1_4 5|'+detail+'|0|0');
}
assert.equal(api.ums_writeFailed,false);
assert.equal(Object.keys(db.work).length,203);
assert.equal(db.work.page201.split('~').length,2);
assert.equal(api.ums_unitField('807',0),'');
const page=db.work.page0;
db.work.page0=page.split('~').slice(0,3).join('~');
assert.equal(api.ums_record('4'),'');
db.work.page0=page;
console.log('PASS final partial page and truncated page rejection');
for(const i of [1,723,726,806]){
 assert.equal(api.ums_record(String(i)),base);
 assert.equal(api.ums_unitField(String(i),1,'identity'),i+' Marine_1_4 5');
 assert.equal(api.ums_unitField(String(i),2,'x'),detail);
 assert.equal(api.ums_unitField(String(i),4,'oc'),'0');
}
db.work.u807=base;
db.work.identity807='legacy';
assert.equal(api.ums_unitField('807',1),'');
assert.equal(api.ums_copy({limit:190},'s'),false);
const target={};
assert.equal(api.ums_copy(target,'s'),true);
assert.deepEqual(target.s,db.work);
db.limit=195;
api.ums_put('missing','1');
assert.equal(api.ums_writeFailed,true);
assert.match(api.ums_error,/Missing bank key missing/);
api.ums_writeFailed=false;
const original=api.BankValueSetFromString;
api.BankValueSetFromString=(b,s,k,v)=>{b[s][k]=v.slice(0,2)};
api.ums_put('cut','long string');
assert(api.ums_writeFailed);
assert.match(api.ums_error,/read-back mismatch at cut/);
api.BankValueSetFromString=original;
api.ums_writeFailed=false;
console.log('PASS 806 packed units, identities 723/726, legacy rejection and rejected partial writes/copies');

// Run the actual bank rotation, commit and fallback helpers for four nonconsecutive players.
const players=[1,4,9,15], saves=[];
Object.assign(api,{
  ums_map:'demo',ums_version:1,ums_lead:1,c_maxPlayers:16,ums_revision:0,
  ums_target:Array(16).fill(0),ums_banks:Array.from({length:32},()=>({})),
  ums_human:p=>players.includes(p),ums_number:Number,ums_section:n=>'map_S'+n,
  ums_int:k=>Number(api.ums_get(k)),BankSave:b=>saves.push(b),
  ums_match:()=>true,ums_teamMask:()=>1,ums_valid:()=>api.ums_get('Check')===api.ums_get('payload')
});
for(const name of ['ums_header','ums_best','ums_preview','ums_choose','ums_destination','ums_publish']){
 const match=bank.match(new RegExp('^(?:bool|int) '+name+'\\(([^)]*)\\) (\\{[^]*?^\\})','m'));
 vm.runInNewContext('function '+name+'('+match[1].replace(/\w+ (\w+)/g,'$1')+') '+match[2].replace(/^    (int|string|bank|bool) /gm,'    let '),api);
}
function write(n,value){
 for(const p of players)api.ums_target[p]=api.ums_destination(p,n);
 api.ums_sec=api.ums_section(n);
 api.ums_src=api.ums_banks[api.ums_target[1]];
 api.ums_src[api.ums_sec]={format:'12',version:'1',map:'demo',count:'1',stage:String(n),
    rev:String(++api.ums_revision),stamp:'10',Check:value,payload:value};
 return api.ums_publish(api.ums_sec);
}
let sourceReads=0;
const readKey=api.BankKeyName;
api.BankKeyName=(source,section,index)=>{sourceReads++;return readKey(source,section,index)};
assert(write(1,'first'));
assert.equal(sourceReads,9); // Three recipients share one source pass.
api.BankKeyName=readKey;
for(const p of players)assert.equal(api.ums_banks[p].map_S1.payload,'first');
console.log('PASS three recipients, nine source reads for nine keys');
assert(write(1,'next'));assert(write(2,'other'));
assert.equal(saves.length,12);
const priorSection=api.ums_sec,priorBank=api.ums_src;
const best=api.ums_best;
api.ums_best=(n,skip)=>skip?0:1;
assert.equal(api.ums_preview(1),1);
assert.equal(api.ums_sec,priorSection);
assert.equal(api.ums_src,priorBank);
api.ums_best=best;
assert(api.ums_choose(1));assert.equal(api.ums_get('payload'),'next');
// Reject a structurally intact but incompatible wait schema before any world edits.
api.ums_fire=phase=>{
  assert.equal(phase,24);
  if(api.ums_get('payload')==='next')api['UMS.Block']='incompatible frame';
};
assert(api.ums_choose(1));
assert.equal(api.ums_get('payload'),'first');
assert.equal(api['UMS.Block'],'');
api.ums_fire=()=>{api['UMS.Block']='incompatible frame'};
assert(!api.ums_choose(1));
api.ums_fire=()=>{};
console.log('PASS incompatible wait schema falls back to older copy or refuses all candidates');
for(const p of players)api.ums_banks[p+16].map_S1.payload='damaged';
assert(api.ums_choose(1));assert.equal(api.ums_get('payload'),'first');
api.ums_banks[31].limit=3;
assert.equal(write(1,'incomplete'),false);assert.equal(saves.length,12);
assert(api.ums_choose(1));assert.equal(api.ums_get('payload'),'first');
delete api.ums_banks[31].limit;
for(let n=0;n<20;n++){
 assert(write(1,'run'+n));assert(api.ums_choose(1));assert.equal(api.ums_get('payload'),'run'+n);
}
assert(api.ums_choose(2));assert.equal(api.ums_get('payload'),'other');
console.log('PASS 20 alternating saves, slots 1/4/9/15, corrupt latest copy, failed fourth writer and stage isolation');

// Model a full bank while capturing the rollback copy. Never touch the live bank.
const ram={};
const scratch={...api,StringToText:x=>x,uxRecoveryCount:0,ums_src:Object.freeze({}),ums_sec:"UMS12_Recovery",ums_backup:true,
 ums_writeFailed:false,DataTableSetString:(_,k,v)=>ram[k]=v,DataTableSetText:(_,k,v)=>ram[k]=v,
 DataTableGetText:(_,k)=>ram[k],DataTableGetString:(_,k)=>ram[k],DataTableValueExists:(_,k)=>k in ram,
 DataTableValueRemove:(_,k)=>delete ram[k], IntToString:String};

for(const n of ['ums_get','ums_put','UMSX_Reserve','UMSX_BankKeyExists','UMSX_BankKeyCount','UMSX_BankValueSetFromText','UMSX_BankValueGetAsText','UMSX_FreeRecovery']){
 const s=(n.startsWith('ums_')?core:tracked).match(new RegExp('^\\w+ '+n+'\\([^)]*\\)\\s*\\{[^]*?^}', 'm'))[0];
 vm.runInNewContext(s.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')').replace(/^    (int|bool|string|bank) /gm,'    let '),scratch);
}
for(let turn=0;turn<20;turn++){
 for(let i=0;i<20008;i++)scratch.ums_put('item'+i,String(i));
 scratch.ums_put('item7','7');
 scratch.UMSX_BankValueSetFromText(scratch.ums_src,scratch.ums_sec,"Name","Оборона");
 scratch.ums_backup=false;
 assert.equal(scratch.ums_get('item7'),'7');
 assert.equal(scratch.ums_get('item20007'),'20007');
 assert.equal(scratch.UMSX_BankKeyCount(null,scratch.ums_sec),20009);
 assert.equal(scratch.UMSX_BankValueGetAsText(null,scratch.ums_sec,'Name'),'Оборона');
 assert(!scratch.ums_writeFailed);
 scratch.UMSX_FreeRecovery();
 assert.equal(Object.keys(ram).length,0);
 scratch.ums_backup=true;
}
console.log('PASS 20 volatile recoveries of 20008 keys plus localized text without bank writes');

// Cross two physical boundaries at the failed Warships record count.
// Cache key lists for the mock engine's indexed enumeration.
const root39={}, clone39={}, names39=new WeakMap();
Object.assign(api,{ums_src:root39,ums_sec:'bulk',ums_writeFailed:false,
 BankKeyCount:(b,s)=>names39.get(b)?.length??0,
 UMSX_BankKeyCount:(b,s)=>api.BankKeyCount(b,s),
 BankValueSetFromString:(b,s,k,v)=>{
    const row=b[s]??={};
    if(!names39.has(b))names39.set(b,[]);
    if(!(k in row))names39.get(b).push(k);
    row[k]=v;
 },BankKeyName:(b,s,i)=>names39.get(b)[i]});
api.UMSX_BeginParts(root39,'bulk');
for(let i=0;i<26750;i++)api.ums_put('IX'+i,'v'+i);
assert.equal(api.UMSX_Pages(root39,'bulk'),2);
assert.equal(api.UMSX_TotalKeyCount(root39,'bulk'),26751);
assert.equal(api.ums_writeFailed,false);
api.ums_put('IX14711','updated');
assert(api.ums_copy(clone39,'bulk'));
api.ums_src=clone39;
for(let i=0;i<26750;i++)assert.equal(api.ums_get('IX'+i),i===14711?'updated':'v'+i);
api.UMSX_ClearParts(clone39,'bulk',false);
assert.equal(api.ums_get('IX26749'),'');
console.log('PASS 26750 records, three bank files, update in part two, full copy and tail removal');

const big40={};
api.ums_src=big40;
api.ums_sec='large';
api.ums_writeFailed=false;
api.UMSX_BeginParts(big40,'large');
for(let i=0;i<91000;i++)api.ums_put('row'+i,'v'+i);
assert.equal(api.UMSX_Pages(big40,'large'),9);
assert.equal(api.ums_writeFailed,false);
for(const i of [0,79999,81000,90999])assert.equal(api.ums_get('row'+i),'v'+i);
big40.large.Parts='32';
assert.equal(api.UMSX_Pages(big40,'large'),-1);
console.log('PASS 91000 records across ten parts and rejection of an invalid manifest');

const staging={saved:{keep:"original"}};
api.ums_sec="UMS12_Staging";
api.ums_src=staging;
api.ums_writeFailed=false;
const writePage=api.BankValueSetFromString;
api.BankValueSetFromString=(b,s,k,v)=>{
    if (b===staging && k==="next64") return;
    writePage(b,s,k,v);
};
api.UMSX_BeginParts(staging,api.ums_sec);
for(let i=0;i<130;i++)api.ums_put("next"+i,String(i));
assert.equal(api.ums_writeFailed,false);
assert.equal(api.UMSX_Pages(staging,api.ums_sec),1);
for(let i=0;i<130;i++)assert.equal(api.ums_get("next"+i),String(i));
assert.deepEqual(staging.saved,{keep:"original"});
api.BankValueSetFromString=writePage;
console.log("PASS rejected staging key spills to next part with intact original");
// Exercise list validation against the actual split-bank and RAM adapters.
const listBank={};
for(const [ctx,root,section] of [[api,listBank,"labels"],[scratch,scratch.ums_src,"UMS12_Recovery"]]){
 Object.assign(ctx,{
  libA55E0401_gv_ums_src:root,libA55E0401_gv_ums_sec:section,
  Wait(){},c_timeReal:1,StringToText:x=>x,IntToString:String,
  BankValueSetFromText:writePage,BankValueGetAsText:(b,s,k)=>b[s][k]
 });
 for(const fn of ["UMSX_BankKeyExists","UMSX_BankValueSetFromText","UMSX_BankValueGetAsText","UMSX_TotalKeyCount","UMSX_ListValid"]){
  const body=tracked.match(new RegExp("^\\w+ "+fn+"\\([^)]*\\)\\s*\\{[^]*?^}","m"))[0];
  vm.runInNewContext(body.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+')').replace(/^    (int|bool|string|bank) /gm,'    let '),ctx);
 }
 if(ctx===api)ctx.UMSX_BeginParts(root,section);
 for(let i=1;i<=9500;i++)ctx.UMSX_BankValueSetFromText(root,section,"NameTmenuL"+i,i===9500?"":"Этап "+i);
 assert(ctx.UMSX_ListValid("menu",9500));
 assert(!ctx.UMSX_ListValid("menu",2147483647));
 assert.equal(ctx.UMSX_BankValueGetAsText(root,section,"NameTmenuL9500"),"");
 if(ctx===api){
    assert(ctx.UMSX_Pages(root,section)>0);
    delete ctx.UMSX_FindPart(root,section,"NameTmenuL9500")[section].NameTmenuL9500;
 }else delete ram["UMS.ram.NameTmenuL9500"];
 assert(!ctx.UMSX_ListValid("menu",9500));
 if(ctx===scratch)ctx.UMSX_FreeRecovery();
}
console.log("PASS 9500 localized list labels across bank parts and recovery RAM, missing empty tail rejected");
const crowded={old:{},newer:{}};
api.BankKeyCount=(b,s)=>s==='old'?8907:s==='newer'?8901:Object.keys(b[s]??{}).length;
assert.equal(api.UMSX_PageLimit(crowded,'next'),64);
assert.equal(api.UMSX_PageLimit(crowded,'old'),5099);
console.log('PASS shard budget includes other slots and excludes overwritten section');
