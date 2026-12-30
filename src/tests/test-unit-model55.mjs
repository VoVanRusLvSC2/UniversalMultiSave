// Exercise the real persistent-child code without running arbitrary map code.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stockControls } from "./stock-controls.mjs";
import { trackedSource } from "./tracked-source.mjs";

const { game: g, controls, table, state, load, template, seat, createWindow, createChild } = stockControls();
if (process.argv[2]) {
    const script = readFileSync(process.argv[2], "utf8").replaceAll("\r\n","\n");
    for (const fn of ["StandardControl","ControlPayload","ObserveString","Properties",
        "libNtve_gf_SetDialogItemCamera","libNtve_gf_SetDialogItemUnitLink"]) {
        const pattern = new RegExp("^\\w+ UMSX_"+fn+"\\([^]*?^}", "m");
        const helper = trackedSource.replaceAll("\r\n","\n").match(pattern)?.[0];
        assert(helper,fn);
        assert.equal(script.split(helper).length,2,fn);
    }
    for (const name of ["PersistentChild50","GraphControl49"]) {
        const helper = template(name).trim().replaceAll("\r\n","\n")
            .replaceAll("DataTableSetString(true,err,", "DataTableSetString(true,UMSX_TableKey(err),");
        assert.equal(script.split(helper).length,2,name);
    }
    assert.match(script,/int UMSF50_Kind\w+\(int index\) \{[^}]*return c_triggerControlTypeUnitModel;/);
}
load(template("PersistentChild50"), "UMSF50_PersistentChild");
load(trackedSource, "UMSX_libNtve_gf_SetDialogItemCamera UMSX_libNtve_gf_SetDialogItemUnitLink");
const kind = g.c_triggerControlTypeUnitModel, key = "test";
let win, id;
const check = phase => g.UMSF50_PersistentChild(key,id,win,kind,phase);
function update(p, camera, unit) {
    g.UMSX_libNtve_gf_SetDialogItemCamera(id,camera,[p]);
    g.UMSX_libNtve_gf_SetDialogItemUnitLink(id,unit,[p]);
}
function startup() {
    win = createWindow();
    id = createChild(win,kind);
    g.UMSX_DialogControlSetSize(id,[1,2],300,200);
    g.UMSX_DialogControlSetPosition(id,[1,2],4,-1,10);
    update(1,"near","first");
    update(2,"far","");
}
startup();
assert(check(0));
g.UMSX_StockPosition47(id);
g.UMSX_Control(key,id,true);
const snapshot = new Map(state.bank);
for (let cycle=0; cycle<100; cycle++) {
    if (cycle%10===5) startup();
    state.swap = cycle%2===1;
    update(1,"future","other");
    update(2,"future","other");
    assert(check(1));
    g.UMSX_Control(key,id,false);
    assert(check(2));
    for (const p of [1,2]) {
        const live = seat(id,g.UMS_GetMappedPlayer(p));
        assert.equal(live[g.c_triggerControlPropertyCamera],p===1 ? "near":"far");
        assert.equal(live[g.c_triggerControlPropertyUnitLink],p===1 ? "first":"");
    }
    assert.deepEqual(state.bank,snapshot);
}
for (const bit of [65536,4194304]) {
    const mask = "Itestu1Prop";
    state.bank.set(mask,snapshot.get(mask)^bit);
    assert.equal(check(1),false);
    state.bank = new Map(snapshot);
    state.bank.delete("Stestu1Prop"+bit);
    assert.equal(check(1),false);
    state.bank = new Map(snapshot);
    const journal = "UMS.ui."+id+".1Prop"+bit;
    const value = table.get(journal);
    table.delete(journal);
    assert.equal(check(2),false);
    table.set(journal,"wrong");
    assert.equal(check(2),false);
    table.set(journal,value);
    assert(check(2));
}
table.set("UMS.xml."+id,true);
assert.equal(check(0),false);
table.delete("UMS.xml."+id);
controls.get(id).parent = createWindow();
for (const phase of [0,1,2]) assert.equal(check(phase),false);
console.log("PASS unit models, 100 rollbacks, swapped seats, empty links, corrupt rows, XML and wrong owner");
