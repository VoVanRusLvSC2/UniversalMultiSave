// Execute the Galaxy identity and table routines against mock native handles.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const src=fs.readFileSync('mod/Automatic.galaxy','utf8');
const code=src.slice(src.indexOf('string ums_remember'),src.indexOf('void ums_view'))
.replace(/^(string|void|unit|bool) (\w+)\(([^)]*)\) \{/gm,(_,t,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1')+') {')
.replace(/^    (int|order|unit|unitgroup|playergroup|timer|trigger|point|string) /gm,'    let ');
const bank={},table={},types={Wave:2,Active:1,'UMS.x':2};
const api={ums_keysReady:false,ums_userKeyCount:0,ums_userKeys:[], UMS_GetObjectId:u=>u.tag,
 ums_sessionKey:k=>'UMS.'+k, ums_unitField:(key,i)=>bank['identity'+key],ums_num:String,ums_get:k=>bank[k]??'',ums_put:(k,v)=>bank[k]=v,
 StringWord:(s,i)=>s.split(' ')[i-1],StringLength:s=>s.length,StringSub:(s,i,j)=>s.slice(i-1,j),
 ums_i:()=>0,ums_f:()=>-1,ums_sameSession:true,UnitGetTag:u=>u.tag,UnitGetType:u=>u.kind,
 UnitOrderCount:u=>u.orders?.length??0,UnitOrder:(u,j)=>u.orders[j],
 OrderGetAbilityCommand:o=>o,AbilityCommandGetAbility:cmd=>cmd,
 c_gameCatalogAbil:1,CatalogEntryIsValid:()=>true,CatalogEntryScope:(_,id)=>id,
 UnitIsValid:Boolean,UnitIsAlive:u=>!u.dead, UnitGroupHasUnit:(g,u)=>g.includes(u),
 c_unitStateInsideTransport:1,c_unitStateUnderConstruction:2,c_unitStateIsTransport:3,
 UnitTestState:(u,t)=>u.state===t,UnitInventoryGroup:()=>null,
 DataTableValueExists:(_,k)=>k in table,DataTableValueType:(_,k)=>types[k],UMSX_DeclaredCount:()=>0,UMSX_IndexedKeys:()=>0,DataTableValueCount:()=>Object.keys(table).length,
 DataTableValueName:(_,i)=>Object.keys(table)[i-1],ums_src:1,ums_sec:1,ums_hash:k=>k,ums_int:k=>Number(bank[k]),ums_bit:v=>v?'1':'0',
 c_dataTypeUnitGroup:39,c_dataTypeInt:2,c_dataTypeBool:1,c_dataTypeUnit:4,UMSX_BankKeyExists:(_,s,k)=>k in bank
};
for(const t of ['String','Unit','Bool','Int']){
 api['DataTableSet'+t]=(_,k,v)=>table[k]=v;
 api['DataTableGet'+t]=(_,k)=>table[k];
}
vm.runInNewContext(code,api);
const hero={tag:5,kind:'Marine'};
bank.identity1=api.ums_remember(hero);
assert.equal(api.ums_existing(1,[hero],'Marine'),hero);
hero.orders=['CAbilMove','CAbilMorph'];
assert.equal(api.ums_existing(1,[hero],'Marine'),null);
hero.orders=['CAbilMove'];
assert.equal(api.ums_existing(1,[hero],'Marine'),hero);
delete hero.orders;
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

// Names come from the compiler, including an entry not yet created in this party.
const declared=['Credits','Bought','Later'];
Object.assign(types,{Credits:2,Bought:1,Later:2});
Object.assign(api,{
 ums_int:k=>Number(bank[k]),UMSX_DeclaredCount:()=>declared.length,UMSX_DeclaredName:i=>declared[i],
 UMSX_DeclaredType:i=>types[declared[i]],DataTableValueRemove:(_,k)=>delete table[k],
 ums_fail:s=>assert.fail(s)
});
for(const k of declared)table['UMS.declared.'+k]=true;
api.ums_userKeys=declared;api.ums_userKeyCount=3;
Object.assign(table,{Credits:0,Bought:false});
api.ums_table(true);
assert.equal(bank.TK2,'D 2 Later');
assert(!('DTCredits' in bank));
for(let i=0;i<100;i++){
 delete table.Credits;
 table.Bought=true;
 table.Later=19;
 api.ums_table(false);
 assert.equal(table.Credits,0);
 assert.equal(table.Bought,false);
 assert(!('Later' in table));
 assert(!table['UMS.VerifyError']);
}
bank.TK0='2 AnotherName';
table.Credits=27;
api.ums_table(false);
assert.equal(table.Credits,27);
assert(!('AnotherName' in table));
assert.match(table['UMS.VerifyError'],/Missing table entry/);
console.log("PASS missing, late and false global table values x100, foreign keys excluded");

// Removing a declared table group must not lose the saved membership.
for(const [name] of src.matchAll(/c_dataType\w+/g))api[name]??=-1;
declared.splice(0,declared.length,"Squad");
types.Squad=39;
table["UMS.declared.Squad"]=true;
api.ums_userKeys=declared;api.ums_userKeyCount=1;
Object.assign(api,{
 c_dataTypeUnitGroup:39,c_unitCountAll:0,
 DataTableGetUnitGroup:(_,k)=>table[k]??null,
 DataTableSetUnitGroup:(_,k,g)=>{table[k]=g;},
 UnitGroupClear:g=>g.length=0,UnitGroupAddUnitGroup:(g,items)=>g.push(...items),
 UnitGroupCount:g=>g.length,UnitGroupUnit:(g,i)=>g[i-1],
 UMS_SaveGroup:(key,g)=>{bank["G"+key]=String(g.length);bank["members"+key]=g.slice();},
 UMS_LoadGroup:key=>bank["members"+key].slice(),
});
delete table["UMS.VerifyError"];
delete bank.TK0;
delete bank.VTK0;
table.Squad=[hero,fresh];
api.ums_table(true);
delete table.Squad;
api.ums_table(false);
assert.deepEqual(table.Squad,[hero,fresh]);
const alias=table.Squad;
for(let i=0;i<100;i++){
 alias.splice(0,alias.length,fresh);
 api.ums_table(false);
 assert.equal(table.Squad,alias);
 assert.deepEqual(alias,[hero,fresh]);
 assert(!table["UMS.VerifyError"]);
}
delete bank.GVTK0;
api.ums_table(false);
assert.match(table["UMS.VerifyError"],/Missing table entry/);
console.log("PASS deleted table unit group, live alias and order x100, missing group payload rejected");

delete table["UMS.VerifyError"];
delete bank.TK0;
declared[0]="Team";
types.Team=40;
table["UMS.declared.Team"]=true;
table.Team=new Set([1,3]);
Object.assign(api,{
 c_dataTypePlayerGroup:40,c_maxPlayers:4,ums_dest:[0,2,1,3],
 DataTableGetPlayerGroup:(_,k)=>{assert(k in table);return table[k];},
 DataTableSetPlayerGroup:(_,k,v)=>table[k]=v,
 PlayerGroupAdd:(g,p)=>g.add(p),PlayerGroupHasPlayer:(g,p)=>g.has(p),
 PlayerGroupClear:g=>g.clear(),PlayerGroupEmpty:()=>new Set()
});
api.ums_table(true);
delete table.Team;
api.ums_table(false);
const team=table.Team;
assert.deepEqual([...team],[2,3]);
for(let i=0;i<100;i++){
 team.clear();team.add(1);
 api.ums_table(false);
 assert.equal(table.Team,team);
 assert.deepEqual([...team],[2,3]);
 assert(!table["UMS.VerifyError"]);
}
console.log("PASS deleted table player group, remapped aliases and repeat loads x100");
