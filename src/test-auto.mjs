// Execute the Galaxy identity and table routines against mock native handles.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const src=fs.readFileSync('Automatic.galaxy','utf8');
const code=src.slice(src.indexOf('string ums_remember'),src.indexOf('void ums_view'))
.replace(/^(string|void|unit) (\w+)\(([^)]*)\) \{/gm,(_,t,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+') {')
.replace(/^    (int|unit|unitgroup|playergroup|timer|trigger|point|string) /gm,'    let ');
const bank={},table={},types={Wave:2,Active:1,'UMS.x':2};
const api={ UMS_GetObjectId:u=>u.tag,
 ums_sessionKey:k=>'UMS.'+k, ums_unitField:(key,i)=>bank['identity'+key],ums_num:String,ums_get:k=>bank[k]??'',ums_put:(k,v)=>bank[k]=v,
 StringWord:(s,i)=>s.split(' ')[i-1],StringLength:s=>s.length,StringSub:(s,i,j)=>s.slice(i-1,j),
 ums_i:()=>0,ums_f:()=>-1,ums_sameSession:true,UnitGetTag:u=>u.tag,UnitGetType:u=>u.kind,
 UnitIsValid:Boolean,UnitIsAlive:u=>!u.dead, UnitGroupHasUnit:(g,u)=>g.includes(u),
 c_unitStateInsideTransport:1,c_unitStateUnderConstruction:2,c_unitStateIsTransport:3,
 UnitTestState:(u,t)=>u.state===t,UnitInventoryGroup:()=>null,
 DataTableValueExists:(_,k)=>k in table,DataTableValueType:(_,k)=>types[k],DataTableValueCount:()=>Object.keys(table).length,
 DataTableValueName:(_,i)=>Object.keys(table)[i-1],ums_src:1,ums_sec:1,ums_hash:k=>k,ums_int:k=>Number(bank[k]),ums_bit:v=>v?'1':'0',
 c_dataTypeInt:2,c_dataTypeBool:1,UMSX_BankKeyExists:(_,s,k)=>k in bank
};
for(const t of ['String','Unit','Bool','Int']){
 api['DataTableSet'+t]=(_,k,v)=>table[k]=v;
 api['DataTableGet'+t]=(_,k)=>table[k];
}
vm.runInNewContext(code,api);
const hero={tag:5,kind:'Marine'};
bank.identity1=api.ums_remember(hero);
assert.equal(api.ums_existing(1,[hero],'Marine'),hero);
assert.equal(api.ums_existing(1,[],'Marine'),null);
assert.equal(api.ums_existing(1,[hero],'Ghost'),null);
hero.dead=true;assert.equal(api.ums_existing(1,[hero],'Marine'),null);
api.ums_sameSession=false;
table['UMS.origin5']='site';
bank.identity1=api.ums_remember(hero);
const fresh={tag:10,kind:'Marine'};
table['UMS.sitesite']=fresh;
assert.equal(api.ums_existing(1,[fresh],'Marine'),fresh);
table['UMS.ambiguoussite']=true;
assert.equal(api.ums_existing(1,[fresh],'Marine'),null);
Object.assign(table,{Wave:2,Active:true,'UMS.x':1});
api.ums_table(true);
Object.assign(table,{Wave:7,Active:false,'UMS.x':3});
api.ums_table(false);
assert.equal(table.Wave,2);assert.equal(table.Active,true);assert.equal(table['UMS.x'],3);
types.Wave=1;table.Wave=false;api.ums_table(false);assert.equal(table.Wave,false);
console.log('PASS handle reuse, death, mismatch, new session, ambiguous site, table rewind, reserved keys and type changes');
