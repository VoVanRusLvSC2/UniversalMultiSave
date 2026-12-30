// Exercise the real stock codec on a sparse label family. Recreating the
// startup dialog in a fresh session must never re-roll a caption on restore.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stockControls } from "./stock-controls.mjs";

const {game, windows, controls, table, state, load, template, paint, seat, createWindow, createChild} = stockControls();
const packed = process.argv[2] && readFileSync(process.argv[2],"utf8").replaceAll("\r","");
for (const [file, name] of [["PersistentChild50","UMSF50_PersistentChild"],["LiveOwner","UMSF48_LiveOwner"]]) {
    const raw = template(file).replaceAll("\r","").trim();
    if (packed) {
        const linked = raw.replaceAll("DataTableSetString(true,err,", "DataTableSetString(true,UMSX_TableKey(err),");
        const versions = [...new Set([raw,linked])].filter(s => packed.includes(s));
        assert.equal(versions.length,1,name);
        assert.equal(packed.split(versions[0]).length,2,name);
    }
    load(raw,name);
}
const width=16, label=game.c_triggerControlTypeLabel;
const slots=Array.from({length:width},(_,i)=>i);
const field=process.argv[3], owner=process.argv[4];
let kind=i=>i?label:-1;
if (packed) {
    // Match all three sites and the complete generated occupancy function.
    // Unrelated helpers in an older archive are insufficient evidence.
    assert(field && owner,"Pass the indexed field expression and its parent after the Galaxy file");
    const start="UMSF50_PersistentChild(k,"+field+","+owner+",";
    const sites=packed.split(start).slice(1);
    assert.equal(sites.length,3,"Missing or duplicate persistent child call");
    const fn=sites[0].match(/^UMSF50_Kind\w+/)?.[0];
    assert(fn);
    for (const phase of [0,1,2])
        assert.equal(sites.filter(s=>s.startsWith(fn+"(i0),"+phase+")")).length,1);
    for (const saving of [true,false])
        assert(packed.includes("UMSX_Control(k,"+field+","+saving+");"));
    const expected=[
        "int "+fn+"(int index) {",
        ...slots.slice(1).map(i=>"    if (index=="+i+") { return c_triggerControlTypeLabel; }"),
        "    return -1;", "}"
    ].join("\n");
    assert.equal(packed.split(expected).length,2,"Missing or duplicate label occupancy table");
    load(expected,fn);
    kind=game[fn];
}
const key=i=>"Caption_"+i;
let parent, ids, rolls=0;
function start() {
    table.clear();
    controls.clear();
    windows.clear();
    parent=createWindow();
    ids=slots.map(i=>{
        if (!i) return game.c_invalidDialogControlId;
        const id=createChild(parent,label);
        const price=String(++rolls);
        for (const p of [1,2]) paint(id,p,p===1?price:"",i+p,p===2);
        return id;
    });
}
function verify(i,phase) {
    return game.UMSF50_PersistentChild(key(i),ids[i],parent,kind(i),phase);
}
function transfer(i,save) {
    const id=ids[i];
    assert(game.UMSF48_LiveOwner(key(i),id,parent,save));
    if (id<=0) return;
    if (save) game.UMSX_StockPosition47(id);
    game.UMSX_Control(key(i),id,save);
}
start();
for (const i of slots) {
    assert(verify(i,0));
    transfer(i,true);
}
const original=ids.map(id=>id>0?structuredClone(controls.get(id).seat):null);
const snapshot=state.bank;
for (let run=0;run<100;run++) {
    state.swap=run%2===1;
    if (run%5===0) start();
    const before=rolls;
    for (const id of ids.slice(1)) {
        for (const p of [1,2]) paint(id,p,"later",-15,p===1);
    }
    for (const i of slots) assert(verify(i,1),table.get("UMS.Block"));
    for (const i of slots) transfer(i,false);
    for (const i of slots) {
        game.UMSX_CheckStock47(key(i),ids[i]);
        assert(verify(i,2),table.get("UMS.VerifyError"));
        if (i) for (const p of [1,2]) {
            assert.deepEqual(seat(ids[i],game.UMS_GetMappedPlayer(p)),original[i][p]);
        }
    }
    assert.equal(rolls,before);
    assert.equal(controls.size,width-1);
    assert.equal(windows.size,1);
    assert(!table.has("UMS.VerifyError"),table.get("UMS.VerifyError"));
}
for (const [slot,field] of [[0,"ICaption_0Child"],[1,"NameTCaption_1u2Prop16"],[2,"ICaption_2u1Flags"]]) {
    state.bank=new Map(snapshot);
    assert(state.bank.delete(field),field);
    assert(!verify(slot,1),field);
    assert(table.delete("UMS.Block"));
}
state.bank=snapshot;
ids[0]=ids[1];
assert(!verify(0,1));
controls.get(ids[2]).parent=parent+1;
assert(!verify(2,1));
assert(!verify(2,2));
console.log("PASS startup captions, 100 rewinds, 20 new sessions, empty strings, swapped seats, missing data and wrong owners");
