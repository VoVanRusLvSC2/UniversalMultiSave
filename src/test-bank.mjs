// Exercise compact and legacy unit records using the actual Galaxy readers.
import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
const core=fs.readFileSync('Core.galaxy','utf8');
const bank=fs.readFileSync('Bank.galaxy','utf8');
const db={},dict={};
const api={
 ums_num:String,ums_dictSize:0,ums_src:db,ums_sec:'work',ums_writeFailed:false,
 StringWord:(s,i)=>s.split(' ')[i-1]??'',StringLength:s=>s.length,
 StringFind:(s,v)=>s.indexOf(v)+1,StringSub:(s,a,b)=>s.slice(a-1,b),
 DataTableValueExists:(_,k)=>k in dict,DataTableSetInt:(_,k,v)=>dict[k]=v,
 DataTableGetInt:(_,k)=>dict[k],BankKeyExists:(b,s,k)=>k in b[s],
 BankValueGetAsString:(b,s,k)=>b[s]?.[k]??'',
 BankValueSetFromString:(b,s,k,v)=>{if(Object.keys(b[s]??{}).length<(b.limit??4096))(b[s]??={})[k]=v},
 BankSectionExists:(b,s)=>s in b,BankSectionRemove:(b,s)=>delete b[s],
 BankKeyCount:(b,s)=>Object.keys(b[s]??{}).length,BankKeyName:(b,s,i)=>Object.keys(b[s])[i],
 BankValueSetFromInt(){},Wait(){},c_timeReal:1
};
db.work={};
for(const [src,fn] of [[core,'ums_get'],[core,'ums_put'],[core,'ums_packUnit'],[core,'ums_unitField'],[core,'ums_record'],[bank,'ums_copy']]){
 const start=src.indexOf(' '+fn+'(',src.search(new RegExp('^(string|void|bool) '+fn+'\\(','m')));
 const code=src.slice(start,src.indexOf('\n}',start)+2)
    .replace(/^ (\w+)\(([^)]*)\)/,(_,n,a)=>'function '+n+'('+a.replace(/\w+ (\w+)/g,'$1') +')')
    .replace(/^    (int|bool|string) /gm,'    let ');
 vm.runInNewContext(code,api);
}
const base='Marine 1 4 5 0 0 0 45 0 0 0 0 0 0 0 -1 45 0 0';
const detail='39 0 0 0 0 0 0 0';
for(let i=1;i<=806;i++){
 api.ums_packUnit(String(i),base+'|'+i+' Marine_1_4 5|'+detail+'|0|0');
}
assert.equal(api.ums_writeFailed,false);
assert.equal(Object.keys(db.work).length,807);
for(const i of [1,723,726,806]){
 assert.equal(api.ums_record(String(i)),base);
 assert.equal(api.ums_unitField(String(i),1,'identity'),i+' Marine_1_4 5');
 assert.equal(api.ums_unitField(String(i),2,'x'),detail);
 assert.equal(api.ums_unitField(String(i),4,'oc'),'0');
}
db.work.u807=base;
db.work.identity807='legacy';
assert.equal(api.ums_unitField('807',1,'identity'),'legacy');
assert.equal(api.ums_copy({limit:750},'s'),false);
const target={};
assert.equal(api.ums_copy(target,'s'),true);
assert.deepEqual(target.s,db.work);
db.limit=800;
api.ums_put('missing','1');
assert.equal(api.ums_writeFailed,true);
console.log('PASS 806 packed units, identities 723/726, legacy reads and rejected partial writes/copies');
