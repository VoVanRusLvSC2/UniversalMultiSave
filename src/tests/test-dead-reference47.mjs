// Run the two public Galaxy codecs with live, null and session-bound dead handles.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
const source=fs.readFileSync("mod/Core.galaxy","utf8");
const table=new Map(), bank=new Map();
const ctx={
  ums_saving:true,ums_sameSession:true,ums_badReferences:0,
  ums_put:(k,v)=>bank.set(k,v),ums_get:k=>bank.get(k),
  ums_num:String,ums_number:Number,ums_sessionKey:k=>"session."+k,
  ums_spawnSite:u=>u.site,ums_uid:u=>u?.alive?3:0,ums_ref:n=>n===3?live:null,
  UnitIsAlive:u=>u.alive,UnitGetTag:u=>u.tag,UnitIsValid:u=>u.valid,
  StringLength:s=>s.length,StringSub:(s,a,b)=>s.slice(a-1,b),
  StringWord:(s,n)=>s.split(" ")[n-1],
  DataTableSetUnit:(_,k,u)=>table.set(k,u),DataTableGetUnit:(_,k)=>table.get(k),
  DataTableValueExists:(_,k)=>table.has(k)
};
for(const name of ["ums_unitToken","ums_decodeUnit","UMS_SaveUnit","UMS_LoadUnit","UMS_SaveGroup","UMS_LoadGroup"]){
  const start=source.indexOf(" "+name+"(");
  assert.ok(start>0);
  vm.runInNewContext("function"+source.slice(start,source.indexOf("\n}",start)+2)
    .replace("string data","data").replace(/string key/g,"key").replace("unitgroup value","value").replace("unit value","value")
    .replace(/\b(string|unit|unitgroup|int|bool) (\w+)/g,"let $2"),ctx);
}
const live={alive:true,tag:4,valid:true}, dead={alive:false,tag:45,valid:true,site:"Pilot_1_3 4"};
for(const [k,v] of [["a",live],["b",null],["c",dead],["d",dead]]){
  ctx.UMS_SaveUnit(k,v);
  assert.equal(ctx.UMS_LoadUnit(k),v);
}
assert.equal(table.size,1);
assert.equal(ctx.ums_badReferences,0);
ctx.ums_saving=false;
ctx.ums_sameSession=false;
assert.equal(ctx.UMS_LoadUnit("c"),null);
ctx.ums_sameSession=true;
for(const change of [{alive:true},{valid:false},{site:"Other"},{tag:46}]){
  table.set("session.dead45",{...dead,...change});
  assert.equal(ctx.UMS_LoadUnit("d"),null);
}
assert.equal(ctx.ums_badReferences,5);
console.log("PASS dead aliases retain identity only within the originating session and matching tombstone");

const roster=new Map([[3,live]]);
Object.assign(ctx,{
 ums_saving:true,ums_loading:false,ums_badReferences:0,ums_sameSession:false,ums_writeFailed:false,
 ums_get:k=>bank.get(k)??"",ums_ref:n=>roster.get(n)??null,
 c_unitCountAll:0,UnitGroupEmpty:()=>[],UnitGroupCount:g=>g.length,
 UnitGroupUnit:(g,n)=>g[n-1],UnitGroupAdd:(g,u)=>{if(!g.includes(u))g.push(u);},
 DataTableSetString:(_,k,v)=>ctx[k]=v
});
ctx.UMS_SaveGroup("party",[dead,live]);
assert.equal(bank.get("g2_party"),"3");
assert.equal(bank.get("g1_party"),bank.get("Rc"));
assert.equal(ctx.UMS_LoadGroup("party")[0],dead);
ctx.ums_saving=false;
ctx.ums_loading=true;
ctx.ums_sameSession=true;
for(let i=0;i<100;i++){
 const current={...live,tag:500+i};
 roster.set(3,current);
 const group=ctx.UMS_LoadGroup("party");
 assert.equal(group.length,2);
 assert.equal(group[0],dead);
 assert.equal(group[1],current);
 assert(!ctx["UMS.VerifyError"]);
}
ctx.ums_sameSession=false;
assert.deepEqual(ctx.UMS_LoadGroup("party"),[]);
assert.match(ctx["UMS.VerifyError"],/party #1/);
ctx.ums_sameSession=true;
for(const value of ["","0","3","03","-1","D 45 other","5"]){
 ctx["UMS.VerifyError"]="";
 bank.set("g1_party",value);
 assert.deepEqual(ctx.UMS_LoadGroup("party"),[]);
 assert.match(ctx["UMS.VerifyError"],/Invalid group/);
}
for(const count of ["","-2","16385","01"]){
 ctx["UMS.VerifyError"]="";
 bank.set("Gparty",count);
 assert.deepEqual(ctx.UMS_LoadGroup("party"),[]);
 assert.match(ctx["UMS.VerifyError"],/Invalid group/);
}
ctx.ums_saving=true;
ctx.ums_loading=false;
ctx.UMS_SaveGroup("stale",[live]);
assert(ctx.ums_writeFailed);
assert.match(ctx.ums_error,/stale #1/);
console.log("PASS mixed group dead and live x100, fresh identities, missing, duplicate, stale and malformed records");

const many=Array.from({length:9000},(_,i)=>({id:i+1,valid:true,alive:true}));
ctx.ums_writeFailed=false;
ctx.ums_uid=u=>u.id;
ctx.ums_ref=id=>many[id-1];
ctx.UMS_SaveGroup("large",many);
assert.equal(ctx.ums_writeFailed,false);
ctx.ums_saving=false;
ctx.ums_loading=true;
const newUnits=many.map(u=>({...u}));
ctx.ums_ref=id=>newUnits[id-1];
const recovered=ctx.UMS_LoadGroup("large");
assert.equal(recovered.length,9000);
for(let i=0;i<9000;i++)assert.equal(recovered[i],newUnits[i]);
ctx.ums_saving=true;
ctx.UMS_SaveGroup("limit",{length:16385});
assert.equal(ctx.ums_writeFailed,true);
assert(!bank.has("Glimit"));
console.log("PASS 9000 ordered group references rebound to fresh units, over-limit header not written");
