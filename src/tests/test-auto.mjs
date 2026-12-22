// Execute the Galaxy identity and table routines against mock native handles.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const src=fs.readFileSync('mod/Automatic.galaxy','utf8');
const code=src.slice(src.indexOf('string ums_remember'),src.indexOf('void ums_view'))
.replace(/^(string|void|unit) (\w+)\(([^)]*)\) \{/gm,(_,t,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+') {')
.replace(/^    (int|unit|unitgroup|playergroup|timer|trigger|point|string) /gm,'    let ');
const bank={},table={},types={Wave:2,Active:1,'UMS.x':2};
const api={ums_keysReady:false,ums_userKeyCount:0,ums_userKeys:[], UMS_GetObjectId:u=>u.tag,
 ums_sessionKey:k=>'UMS.'+k, ums_unitField:(key,i)=>bank['identity'+key],ums_num:String,ums_get:k=>bank[k]??'',ums_put:(k,v)=>bank[k]=v,
 StringWord:(s,i)=>s.split(' ')[i-1],StringLength:s=>s.length,StringSub:(s,i,j)=>s.slice(i-1,j),
 ums_i:()=>0,ums_f:()=>-1,ums_sameSession:true,UnitGetTag:u=>u.tag,UnitGetType:u=>u.kind,
 UnitIsValid:Boolean,UnitIsAlive:u=>!u.dead, UnitGroupHasUnit:(g,u)=>g.includes(u),
 c_unitStateInsideTransport:1,c_unitStateUnderConstruction:2,c_unitStateIsTransport:3,
 UnitTestState:(u,t)=>u.state===t,UnitInventoryGroup:()=>null,
 DataTableValueExists:(_,k)=>k in table,DataTableValueType:(_,k)=>types[k],UMSX_IndexedKeys:()=>0,DataTableValueCount:()=>Object.keys(table).length,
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
api.ums_indexUserKeys();
assert(api.ums_keysReady);
api.DataTableValueName=()=>assert.fail('Enumerated temporary recovery entries');
for(let i=0;i<24000;i++)table['UMS.ram.'+i]=i;
api.ums_table(true);
Object.assign(table,{Wave:7,Active:false,'UMS.x':3});
api.ums_table(false);
assert.equal(table.Wave,2);assert.equal(table.Active,true);assert.equal(table['UMS.x'],3);
types.Wave=1;table.Wave=false;api.ums_table(false);assert.equal(table.Wave,false);
console.log('PASS handle reuse, death, mismatch, new session, ambiguous site, table rewind, reserved keys and type changes');

// Reuse an inventory only if both identical items still occupy their own slots.
const world=fs.readFileSync('mod/World.galaxy','utf8');
for (const name of ["ums_matchItem","ums_matchBag"]) {
 const fn=world.match(new RegExp("^(unit|bool) "+name+"\\(([^)]*)\\) (\\{[^]*?^\\})","m"));
 vm.runInNewContext("function "+name+"("+fn[2].replace(/\w+ (\w+)/g,"$1")+") "+fn[3].replace(/^    (string|unit|int) /gm,"    let "),api);
}
const items=[{tag:31,kind:"Potion",slot:2},{tag:32,kind:"Potion",slot:3}];
for (const [i,item] of items.entries())bank["identity"+(2+i)]=api.ums_remember(item);
Object.assign(api,{ums_sameSession:true,ums_int:()=>3,ums_bagStart:[0,2,0,0],ums_dest:[0,1],
 UnitInventoryContainer:()=>1,UnitInventorySlot:item=>item.slot,UnitGetOwner:()=>1,
 ums_record:i=>"Potion "+i,ums_i:(s,n)=>n===18?Number(s.split(" ")[1]):1,UnitGroupCount:b=>b.length,c_unitCountAll:0});
assert(api.ums_matchBag(1,items));
items[1].slot=2;
assert(!api.ums_matchBag(1,items));
items[1].slot=3;
assert(!api.ums_matchBag(1,items.slice(1)));
api.ums_sameSession=false;
assert(!api.ums_matchBag(1,items));
console.log("PASS identical inventory items distinguished by tag and slot, stale inventories rejected");
