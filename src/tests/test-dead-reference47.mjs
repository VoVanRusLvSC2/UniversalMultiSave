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
for(const name of ["UMS_SaveUnit","UMS_LoadUnit"]){
  const start=source.indexOf(" "+name+"(");
  assert.ok(start>0);
  vm.runInNewContext("function"+source.slice(start,source.indexOf("\n}",start)+2)
    .replace(/string key/g,"key").replace("unit value","value")
    .replace(/\b(string|unit|int) (\w+)/g,"let $2"),ctx);
}
const live={alive:true,tag:4,valid:true}, dead={alive:false,tag:45,valid:true,site:"Pilot_1_3 4"};
for(const [k,v] of [["a",live],["b",null],["c",dead],["d",dead]]){
  ctx.UMS_SaveUnit(k,v);
  assert.equal(ctx.UMS_LoadUnit(k),v);
}
assert.equal(table.size,1);
assert.equal(ctx.ums_badReferences,0);
ctx.ums_sameSession=false;
assert.equal(ctx.UMS_LoadUnit("c"),null);
ctx.ums_sameSession=true;
for(const change of [{alive:true},{valid:false},{site:"Other"},{tag:46}]){
  table.set("session.dead45",{...dead,...change});
  assert.equal(ctx.UMS_LoadUnit("d"),null);
}
assert.equal(ctx.ums_badReferences,5);
console.log("PASS dead aliases retain identity only within the originating session and matching tombstone");
