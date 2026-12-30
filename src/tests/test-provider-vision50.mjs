// Execute the four Galaxy field phases against a sparse bank and a swapped lobby.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const body = fs.readFileSync("ums_scenario/galaxy/VisionProvider50.galaxy","utf8");
const store = new Map();
const errors = [];
const ctx = {
    UMS_SaveInt:(k,v)=>store.set(k,v), UMS_LoadInt:k=>store.get(k)??0,
    UMS_LoadBool:k=>store.get("B"+k)??false,
    libA55E0401_gf_GuiGet:k=>String(store.get(k.slice(1))??""),
    UMS_GetMappedPlayer:p=>ctx.seats[p], RegionFromId:id=>id, IntToString:String,
    UMSR47_Find:h=>ctx.umsr47Live.indexOf(h),
    DataTableSetString:(_,category,message)=>errors.push([category,message]),
    total:3, seats:[0,1,2,3], views:["observer","p1",null,"p3"],
    umsr47Live:[null,"p3","observer","p1"], umsr47Player:[null,3,0,1],
    umsr47Area:[null,17,17,17], umsr47Recipe:[null,5,5,5],
    umsr47Active:[null,false,true,true],
};
for (const part of body.replaceAll("\r","").split("\n// @").slice(1)) {
    const [name,...lines] = part.split("\n");
    const statements = lines.join("\n").replaceAll("@field","views[i0]")
        .replaceAll("@size","4").replaceAll("@recipe","5").replaceAll("@area","17")
        .replaceAll("@prefix",'"SightRef1_"');
    vm.runInNewContext(`function ${name}(){let i0,n,slot,count,key,previous,position; ${statements}\nreturn true;}`,ctx);
}
for (let slot=1;slot<=ctx.total;slot++) {
    store.set("Sight47_"+slot,5);
    store.set("Sight47_"+slot+"P",ctx.umsr47Player[slot]+1);
    store.set("BSight47_"+slot,ctx.umsr47Active[slot]);
}
assert.ok(ctx.save());
assert.equal(store.get("SightRef1_"),3);
ctx.seats=[0,3,2,1];
ctx.umsr47Player=[null,1,0,3];
for (let round=0;round<100;round++) {
    ctx.views.fill("future");
    ctx.umsr47Live=[null,"p3-"+round,"observer","p1-"+round];
    assert.ok(ctx.check());
    assert.ok(ctx.load());
    assert.ok(ctx.verify());
    assert.deepEqual(ctx.views,["observer","p3-"+round,null,"p1-"+round]);
    ctx.views[1]="changed";
}
assert.equal(errors.length,0);
for (const [k,v] of [["SightRef1_0i0",undefined],["SightRef1_2",3],["Sight47_1",6],
    ["Sight47_3P",4],["SightRef1_1i0",3]]) {
    const original=store.get(k);
    store.set(k,v);
    const before=[...ctx.views];
    assert.equal(ctx.check(),false,k);
    assert.deepEqual(ctx.views,before);
    store.set(k,original);
}
for (const target of [0,3,4,-1]) {
    ctx.seats[3]=target;
    assert.equal(ctx.check(),false);
}
ctx.seats[3]=1;
assert.ok(ctx.load());
ctx.umsr47Active[1]=true;
assert.equal(ctx.verify(),undefined);
assert.equal(errors.at(-1)[0],"UMS.VerifyError");
ctx.umsr47Area[1]=42;
assert.equal(ctx.save(),undefined);
assert.equal(errors.at(-1)[0],"UMS.Block");
console.log("PASS provider vision, swapped seats, sparse holes, 100 rollbacks and corruption");
