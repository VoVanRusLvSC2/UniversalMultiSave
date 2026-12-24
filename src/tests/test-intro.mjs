// Run the real validator with a minimal cinematic-only checkpoint.
import assert from 'node:assert/strict';
import {bankFixture} from './bank-fixture.mjs';
const {record,env}=bankFixture();
assert.equal(env.ums_valid(true),true);
Object.assign(record,{IXC:'1',IXC0C:'-1',IXC0P:'1',SXC0E:'Unit,Marine,LifeMax',SXC0F:'',SXC0V:'0'});
assert.equal(env.ums_valid(true),true);
for(const key of ['IXC0C','IXC0P','SXC0E','SXC0F','SXC0V']){
 const value=record[key];
 delete record[key];
 assert.equal(env.ums_valid(true),false);
 record[key]=value;
}
// UMSX_CatalogLinkReplace uses kind -2, a numeric catalog path and
// an optional empty replacement. Both capture and restore validate this row.
Object.assign(record,{IXC0C:'-2',IXC0P:'0',SXC0E:'A',SXC0F:'3',SXC0V:''});
for(const saving of [true,false]){
 env.ums_saving=saving;
 for(const path of ['3','0','127']){
  record.SXC0F=path;
  assert.equal(env.ums_valid(true),true,'CatalogLinkReplace '+path+' saving='+saving);
 }
 for(const path of ['','-1','3x','03','99999999999']){
  record.SXC0F=path;
  assert.equal(env.ums_valid(true),false,path);
 }
 record.SXC0F='3';
 record.IXC0C='-3';
 assert.equal(env.ums_valid(true),false);
 record.IXC0C='-2';
}
env.ums_saving=true;
console.log('PASS catalog link replacement rows validate on capture and load, including an empty replacement');
for(const bad of ['-1','1x','9999999']){
 record.IXC=bad;
 assert.equal(env.ums_valid(true),false);
}
for(const k of Object.keys(record)) if(k.startsWith('IXC')||k.startsWith('SXC'))delete record[k];
console.log('PASS catalog records distinguish empty fields and zero from missing keys before restore');
for (const count of ['', 'NaN', '-1', '1', '2147483647']) {
 record.IXTCount=count;
 assert.equal(env.ums_valid(true),false);
}
Object.assign(record,{IXTCount:'1',IXT0:'9',SXT0:'Stim'});
assert.equal(env.ums_valid(true),false);
record.IXT0C='0';
assert.equal(env.ums_valid(true),true);
for (const invalid of ['0','128','-1','9foo']) {
 record.IXT0=invalid;
 assert.equal(env.ums_valid(true),false);
}
for(const saving of [true,false]){
 env.ums_saving=saving;
 for(const p of [0,1,15]){
  for(const [kind,link] of [[4,"Buff"],[5,"Req"],[6,"Requirements"],[7,"Restrictions"],[8,"Marine"]]){
   record.IXT0K=String(kind);
   record.SXT0=link;
   for(const flag of [0,4]){
    record.IXT0=String(p*8+flag);
    record.SXT0Cap="0 -1";
    assert.equal(env.ums_valid(true),kind!==8||flag===0,"technology "+kind+" player "+p+" flag "+flag);
   }
   record.IXT0=String(p*8);
   if(kind===8){
    for(const bad of ["","0","0 foo","0 1 2","0 01"]){
     record.SXT0Cap=bad;
     assert.equal(env.ums_valid(true),false);
    }
   }
   if(kind===6||kind===7){
    record.SXT0="Wrong";
    assert.equal(env.ums_valid(true),false);
   }
  }
 }
 for(const bad of ["","3","9","05","5x"]){
  record.IXT0K=bad;
  assert.equal(env.ums_valid(true),false);
 }
}
delete record.IXT0K;
delete record.SXT0Cap;
env.ums_saving=true;
console.log("PASS extended technology bank records, flags, player bounds and production limits");
record.IXT0='14';
record.SXT0='';
assert.equal(env.ums_valid(true),false);
record.SXT0='Marine';
assert.equal(env.ums_valid(true),true);
delete record.emptyWorld;
assert.equal(env.ums_valid(true),false);
assert.match(env.ums_error,/object count/);
record.emptyWorld='1';
record.count='broken';
assert.equal(env.ums_valid(false),false);
delete record.count;
assert.equal(env.ums_valid(false),false);
record.count='0';
record.Check='43';
assert.equal(env.ums_valid(true),false);
console.log('PASS cinematic-only checkpoint, malformed and absent count, checksum mismatch');

record.Check="42";
record.count="2";
record.placed91="2";
const base="Marine 1 32 64 0 0 0 40 0 0 0 0 0 0 0 -1 40 0 0 0 0";
const item="Item 0 32 64 0 0 1 40 0 0 0 0 0 0 0 -1 0 3 40 0 0 0 0";
let row=item;
Object.assign(env,{ums_bound:1,ums_ids:[91],ums_record:k=>k==="1"?base:row,
 StringWord:(s,i)=>s.split(" ")[i-1]??"",ums_i:(s,i)=>parseInt(s.split(" ")[i-1],10)||0,
 c_gameCatalogUnit:1,CatalogEntryIsValid:()=>true,ums_number:Number,
 ums_unitField:(key,i)=>i===1?"123":"0"});
assert(env.ums_valid(true));
for (const count of ["NaN","-1","1","1x","16385",""]) {
    record.magFlights=count;
    assert(!env.ums_valid(false));
}
record.magFlights="1";
record.magFlight1="1 payload";
assert(env.ums_valid(true)); // Legacy same-match identity without a saved target index.
record.magSchema="2";
assert(!env.ums_valid(true));
record.magSchema="1";
for (const invalid of ["0 payload 0","3 payload 0","1x payload 2","1 payload","1 payload -1",
                       "1 payload 3","1 payload 2a","1 payload 2 move 4","1 payload 2 move 4 5 6"]) {
    record.magFlight1=invalid;
    assert(!env.ums_valid(true),invalid);
}
for (const valid of ["1 payload 0","1 payload 2","1 payload 2 move 4 5"]) {
    record.magFlight1=valid;
    assert(env.ums_valid(true));
}
delete record.magFlights;
assert(!env.ums_valid(true));
delete record.magSchema;
delete record.magFlight1;
console.log("PASS deployed child host and target references validated before rebuilding");
for(const bad of ["junk","-1","3","2junk",""]){
 record.placed91=bad;
 assert(!env.ums_valid(true));
}
delete record.placed91;
assert(env.ums_valid(true));
record.placed91="0";
assert(env.ums_valid(true));
for(const field of [2,6,7,17,18]){
 const parts=item.split(" ");parts[field-1]="bad";
 row=parts.join(" ");
 assert(!env.ums_valid(false));
}
row=item.split(" ").slice(0,20).join(" ");
assert(!env.ums_valid(true));
console.log("PASS reject invalid placed references, neutral owner coercion, malformed parents and truncated slots");
