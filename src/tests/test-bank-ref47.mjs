// Exercise the actual handle codec without touching profile data.
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";

const source=fs.readFileSync("ums_scenario/galaxy/BankReference.galaxy","utf8")
    .replaceAll("@last","1")
    .replace("@encode",'if(name=="Known"){return 1;}')
    .replace("@decode",'if(key==1){return BankLoad("Known",player);}')
    .replace(/^(int|bool|void|bank) /gm,"function ")
    .replace(/(?<=[(,])(bank|string) /g,"")
    .replace(/^    (int|string) /gm,"    let ");
const data=new Map(), opened=[], errors=[];
const ctx={
    c_maxPlayers:16, BankPlayer:x=>x.owner, BankName:x=>x.name,
    libA55E0401_gv_ums_src: {}, libA55E0401_gv_ums_sec: "slot",
    UMSX_BankKeyExists:(_,section,key)=>section==="slot" && key.startsWith("I") && data.has(key.slice(1)),
    UMS_SaveInt:(k,v)=>data.set(k,v),UMS_LoadInt:k=>data.get(k)??0,
    DataTableSetString:(_,k,v)=>errors.push([k,v]),
    UMS_GetMappedPlayer:p=>p===1?3:p,
    BankLoad:(name,owner)=>{opened.push(name);return {name,owner};}
};
vm.runInNewContext(source,ctx);
const k="field_1", removed={name:"",owner:1}, live={name:"",owner:3};
ctx.UMS47_bankSave(k,removed);
assert.equal(data.get(k),3);
assert.equal(ctx.UMS47_bankValid(k,live),true);
assert.equal(ctx.UMS47_bankLoad(k,live),live);
assert.equal(ctx.UMS47_bankMatches(k,live),true);
assert.equal(ctx.UMS47_bankMatches(k,removed),false);
for(const wrong of [null,removed,{name:"Known",owner:3},{name:"Other",owner:3}]){
    assert.equal(ctx.UMS47_bankValid(k,wrong),false);
}
ctx.UMS47_bankSave(k,null);
assert.equal(ctx.UMS47_bankLoad(k,live),null);
assert.equal(ctx.UMS47_bankMatches(k,null),true);
assert.equal(ctx.UMS47_bankMatches(k,live),false);
assert.deepEqual(opened,[]);
ctx.UMS47_bankSave(k,{name:"Known",owner:1});
assert.deepEqual(ctx.UMS47_bankLoad(k,null),{name:"Known",owner:3});
assert.equal(ctx.UMS47_bankMatches(k,{name:"Known",owner:3}),true);
for(const wrong of [null,{name:"Known",owner:1},{name:"Other",owner:3}]){
    assert.equal(ctx.UMS47_bankMatches(k,wrong),false);
}
data.delete(k+"Owner");
assert.equal(ctx.UMS47_bankValid(k,null),false);
assert.equal(ctx.UMS47_bankLoad(k,null),null);
assert.equal(ctx.UMS47_bankMatches(k,{name:"Known",owner:0}),false);
data.set(k+"Owner",0);
assert.equal(ctx.UMS47_bankValid(k,null),true);
ctx.UMS47_bankSave(k,{name:"Other",owner:1});
assert.equal(errors.length,1);
assert.deepEqual(opened,["Known"]);
for(const owner of [-1,16]){
    ctx.UMS47_bankSave("invalid",{name:"Known",owner});
    assert.equal(data.has("invalid"),false);
    data.set(k+"Owner",owner);
    assert.equal(ctx.UMS47_bankLoad(k,null),null);
}
assert.equal(errors.length,3);
data.set(k+"Owner",0);
data.set(k,4);
assert.equal(ctx.UMS47_bankValid(k,live),false);
assert.deepEqual(opened,["Known"]);
console.log("PASS unnamed bank references require the same live field and mapped owner, unknown names remain blocked");
