// Execute the mod's real startup hooks and player-event bank codec.
// The active-group ordinals are evaluated once, when a game starts.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const source = fs.readFileSync(new URL("../mod/tracked/Subscriptions.galaxy", import.meta.url), "utf8");
const end = source.indexOf("void UMSX_TriggerAddEventUnitRegion(");
assert(end > 0);
const code = source.slice(0, end)
    .replace(/^(?:bool|void) UMS/gm, "function UMS")
    .replace(/\b(?:trigger|string|int|bool) (?=\w+[,)]|\w+,bool)/g, "")
    .replace(/^(\s*)(?:trigger|string|int|bool) /gm, "$1let ");
const bank = new Map(), table = new Map(), registered = [];
const env = {
    IntToString:String, StringToInt:Number, c_maxPlayers:16, c_invalidDialogControlId:-1,
    TriggerGetFunction:t=>t.callback, TriggerAddEventDialogControl:(...args)=>registered.push(args),
    UMS_SaveString:(k,v)=>bank.set(k,v), UMS_LoadString:k=>bank.get(k)??"",
    DataTableValueExists:(_,k)=>table.has(k), libA55E0401_gv_ums_route:[]
};
for (const kind of ["Trigger","Int"]) {
    env["DataTableGet"+kind]=(_,k)=>table.get(k);
    env["DataTableSet"+kind]=(_,k,v)=>table.set(k,v);
}
vm.runInNewContext(code,env);
function start(seats) {
    table.clear();
    registered.length=0;
    const owner={callback:"Choose"};
    for (const seat of seats) env.UMSX_TriggerAddEventDialogControl(owner,seat,-1,1);
    return owner;
}
let owner=start([1,3]);
const snapshot=save=>env.UMSX_PlayerEventSnapshot("x",owner,"Choose",2,save);
assert(snapshot(true));
assert.deepEqual([...bank.values()],["1","3"]);
env.libA55E0401_gv_ums_route[1]=2;
env.libA55E0401_gv_ums_route[3]=4;
owner=start([2,4]);
for (let i=0;i<100;i++) assert(snapshot(false));
assert.equal(registered.length,2);
owner=start([4,2]);
assert(!snapshot(false));
owner=start([2,4,4]);
assert(!snapshot(false));
owner=start([2]);
env.UMSX_TriggerAddEventDialogControl(owner,4,19,1);
assert(!snapshot(false));
owner=start([2,4]);
for (const bad of ["","03","1","0","4","x"]) {
    bank.set("xListen1",bad);
    assert(!snapshot(false));
}
bank.set("xListen1","3");
assert(snapshot(false));
owner={callback:"Choose"};
assert(!snapshot(false));
console.log("Active-click registration and mapped player readback passed");
