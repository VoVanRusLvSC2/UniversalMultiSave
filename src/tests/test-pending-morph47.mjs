import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const src=fs.readFileSync("mod/Automatic.galaxy","utf8");
const ctx={UnitOrderCount:u=>u.length,UnitOrder:(u,i)=>u[i],
    OrderGetAbilityCommand:x=>x,AbilityCommandGetAbility:x=>x,
    c_gameCatalogAbil:1,CatalogEntryIsValid:(_,x)=>x!=="unknown",
    CatalogEntryScope:(_,x)=>{assert.notEqual(x,"unknown");return x==="convert"?"CAbilMorph":"CAbilTrain";}};
const start=src.indexOf("bool ums_pendingMorph(");
assert.ok(start>=0);
vm.runInNewContext(src.slice(start,src.indexOf("\n}",start)+2)
    .replace("bool ","function ").replace("unit u","u").replace(/\b(int|order|string) /g,"let "),ctx);
for (const orders of [[],[null],["unknown"],["train","train"]]) assert.equal(ctx.ums_pendingMorph(orders),false);
for (const orders of [["convert"],["train","convert"],["convert","train"]]) assert.equal(ctx.ums_pendingMorph(orders),true);
assert.match(src.slice(src.indexOf("unit ums_existing(")),/ums_pendingMorph\(u\).*return null/);
console.log("PASS morph in active or queued orders excludes a survivor even when the current type matches");
