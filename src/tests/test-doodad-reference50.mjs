// The same placement receives a different live object in a new game.
// Exercise the shipped Galaxy functions with an isolated manifest and bank.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const code = fs.readFileSync("ums_scenario/galaxy/DoodadReference.galaxy", "utf8")
    .replaceAll("@last", "2")
    .replace("@encode", "if(value==DoodadFromId(7))return 1; if(value==DoodadFromId(21))return 2;")
    .replace("@decode", "if(key==1)return DoodadFromId(7); if(key==2)return DoodadFromId(21);")
    .replace(/^(int|bool|void|doodad) /gm, "function ")
    .replace(/(?<=[(,])(doodad|string) /g, "")
    .replace(/^    int /gm, "    let ");
const sites = new Map(), bank = new Map(), errors = [];
const ctx = {
    UMS_SaveInt: (k,v) => bank.set(k,v),
    UMS_LoadInt: k => bank.get(k) ?? 0,
    DoodadFromId: id => sites.get(id) ?? null,
    DataTableSetString: (_,key,message) => errors.push([key,message])
};
vm.runInNewContext(code,ctx);
const k = "cell_3";
sites.set(7,{});
sites.set(21,{});
for (const saved of [null,7,21]) {
    const original = sites.get(saved) ?? null;
    ctx.UMS47_doodadSave(k,original);
    for(let i=0;i<100;i++){
        sites.set(7,{});
        sites.set(21,{});
        const other = sites.get(saved===7?21:7);
        assert.equal(ctx.UMS47_doodadValid(k),true);
        assert.equal(ctx.UMS47_doodadMatches(k,other),false);
        if (saved!==null) assert.equal(ctx.UMS47_doodadMatches(k,original),false);
        const current = ctx.UMS47_doodadLoad(k,other);
        assert.equal(current,sites.get(saved) ?? null);
        assert.equal(ctx.UMS47_doodadMatches(k,current),true);
    }
}
sites.delete(21);
assert.equal(ctx.UMS47_doodadValid(k),false);
assert.equal(ctx.UMS47_doodadMatches(k,null),false);
assert.deepEqual(errors,[]);
ctx.UMS47_doodadSave(k,{});
assert.equal(errors[0][0],"UMS.Block");
assert.equal(bank.get(k),3);
for (const invalid of [-1,0,4]) {
    bank.set(k,invalid);
    assert.equal(ctx.UMS47_doodadValid(k),false);
    assert.equal(ctx.UMS47_doodadMatches(k,null),false);
}
console.log("PASS placed references, fresh handles, missing targets and corrupt ordinals");
