import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
const code=fs.readFileSync("ums_scenario/galaxy/WaveMembership.galaxy","utf8")
    .replace("bool UMS47_WaveMatches(wave value,string key)","function UMS47_WaveMatches(value,key)")
    .replace(/^(wave|int|void)(?:\[(\d+)\])? (ums47\w+);/gm,
        (_,type,count,key)=>"var "+key+"="+(count?"[]":"0")+";")
    .replace("wave UMS47_ResolveWave(unit owner,string key)","function UMS47_ResolveWave(owner,key)")
    .replace("void UMS47_RememberWave(wave value,string key)","function UMS47_RememberWave(value,key)")
    .replace(/^    (unitgroup|int|wave|unit) /gm,"    let ");
let restored=[10,20,30];
const api={UMS_LoadInt:()=>3,UMS_LoadGroup:()=>restored,AIWaveGetUnits:w=>w.members,
    UnitGroupCount:g=>g.length,UnitGroupHasUnit:(g,u)=>g.includes(u),
    UnitGroupUnit:(g,i)=>g[i-1],c_unitCountAll:0};
vm.runInNewContext(code,api);
const match=members=>api.UMS47_WaveMatches({members},"demo");
assert(match([30,10,20]));
for(const changed of [null,[],[10,20],[10,20,31],[10,20,30,40]]) assert(!match(changed));
restored=[10,20];
assert(!match([10,20,30]));
console.log("PASS missing, replaced, excess and unresolved wave members rejected independently of iteration order");

restored=[10,20,30];
const live={members:[20]};
let token, outside=null;
Object.assign(api,{
    UMS_SaveInt:(k,n)=>{token=n;},UMS_LoadInt:k=>k.endsWith("N")?3:token,
    AIUnitGetWave:u=>live.members.includes(u)?live:outside,
    AIWaveAddUnit:(w,u)=>w.members.push(u),UnitIsAlive:Boolean,UnitIsValid:Boolean,
    libA55E0401_gv_ums_sameSession:true
});
api.UMS47_RememberWave(live,"demo");
const resolve=()=>api.UMS47_ResolveWave(10,"demo");
for (const risk of ["foreign","replaced","other","excess"]){
    api.libA55E0401_gv_ums_sameSession=risk!=="foreign";
    outside=risk==="other"?{members:[10]}:null;
    token=risk==="replaced"?1025:1;
    live.members=risk==="excess"?[20,40]:[20];
    const before=[...live.members];
    assert.equal(resolve(),null);
    assert.deepEqual(live.members,before);
}
live.members=[20];
for(let i=0;i<100;i++) assert.equal(resolve(),live);
assert.deepEqual(live.members,[20,10,30]);
console.log("PASS detached members rejoin the original wave once, stale or foreign references rejected");
