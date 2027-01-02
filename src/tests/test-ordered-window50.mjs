// Execute the ordered templates and the mod's real stock-control codecs.
// IDs, player groups, typed bank cells and game getters stand in for SC2.
import assert from "node:assert/strict";
import { stockControls } from "./stock-controls.mjs";

const {game, windows, controls, table, state, load, template, paint, seat, createWindow, createChild} = stockControls();
load(template("OrderedWindow50"),"UMSF50_OrderedChild");

// Same interpolation contract as Layout::code. Index 0 stays vacant.
const order = ["Image","Button","Label","Image"];
const prefix = "UMS.ordered.";
const slots = [0,1,2], active = [1,2];
const children = order.map((kind,i) => {
    const named = i===1;
    const key = named ? '"Pick_"+IntToString(umsOrderedIndex)' : 'umsOrderedKey+"m'+i+'"';
    const id = named ? "picks[umsOrderedIndex]" : "0";
    return 'if (!UMSF50_OrderedChild(umsOrderedPass,pages[umsOrderedIndex],umsOrderedLive,'+
        key+','+id+',c_triggerControlType'+kind+','+!named+')) { return false; }'+
        (named ? 'if (umsOrderedPass==2) { '+id+'=DataTableGetInt(true,"UMS.ordered."+'+key+'); }' : "");
}).join("\n");
load(template("OrderedPanel50")
    .replace("@complete","@width==1 || umsOrderedCount==0 || umsOrderedCount==@width-1")
    .replaceAll("@count",String(order.length)).replaceAll("@width","3")
    .replaceAll("@owner","pages[umsOrderedIndex]").replaceAll("@key","Page")
    .replaceAll("@address",'"Page_"+IntToString(umsOrderedIndex)').replaceAll("@children",children),
    "UMSF50_OrderedPage");
const phase = step => game.UMSF50_OrderedPage(step);
function empty() {
    table.clear(); windows.clear(); controls.clear();
    game.pages = [-1,-1,-1]; game.picks = [-1,-1,-1];
}
function author() {
    for (const i of active) {
        const owner=game.pages[i]=createWindow();
        for (const [j,kind] of order.entries()) {
            const id=createChild(owner,game["c_triggerControlType"+kind]);
            if (j===1) game.picks[i]=id;
            else table.set(prefix+"Page_"+i+"m"+j,id);
            for (const p of active)
                paint(id,p,p===2 ? "" : "name"+i+j,i*20+j+p,p===1);
        }
    }
}
function capture() {
    state.bank=new Map();
    for (const i of slots) {
        const key="Page_"+i, id=game.picks[i], owner=game.pages[i];
        game.UMS_SaveBool(key+"Live",owner>0);
        if (owner>0) {
            state.bank.set("layoutdialog_"+key,"0 absolute");
            state.bank.set("dialog_"+key,"6 0 320 240 4 -35 7 0.75 1 0 0 0 1 1");
            state.bank.set("NameUIdialog_"+key,"");
            state.bank.set("imgdialog_"+key,"");
        }
        assert(game.UMSF48_SaveRaw("Pick_"+i,id,owner,game.c_triggerControlTypeButton));
        if (id>0) {
            game.UMSX_StockPosition47(id);
            game.UMSX_Control("Pick_"+i,id,true);
        }
    }
    assert(phase(0),table.get("UMS.Block"));
    return state.bank;
}
function apply(saved) {
    state.bank=saved;
    for (const i of slots) assert(game.UMSF49_WindowRecord("Page_"+i));
    assert(phase(1),table.get("UMS.Block"));
    assert(phase(2),table.get("UMS.VerifyError"));
    for (const i of slots) {
        const key="Pick_"+i;
        const id=game.picks[i]=game.UMSF48_PrepareRaw(key,game.picks[i],game.pages[i],game.c_triggerControlTypeButton);
        if (id>0) game.UMSX_Control(key,id,false);
    }
    assert(phase(3),table.get("UMS.VerifyError"));
    assert(!table.get("UMS.VerifyError"),table.get("UMS.VerifyError"));
}
empty();
const absent=capture();
author();
const initial=structuredClone([...controls.values()]);
const saved=capture();
function verify() {
    assert.equal(windows.size,2);
    assert.equal(controls.size,8);
    for (const i of active) {
        const ids=windows.get(game.pages[i]);
        assert.equal(game.picks[i],ids[1]);
        assert.equal(ids.length,order.length);
        for (const [j,id] of ids.entries()) {
            const before=initial[(i-1)*order.length+j];
            assert.equal(controls.get(id).kind,before.kind);
            assert.equal(controls.get(id).parent,game.pages[i]);
            if (j!==1) assert.equal(table.get(prefix+"Page_"+i+"m"+j),id);
            for (const p of active)
                assert.deepEqual(seat(id,game.UMS_GetMappedPlayer(p)),before.seat[p]);
        }
    }
}
function mutate() {
    for (const id of controls.keys())
        for (const p of active) paint(id,p,"later",-15,p===2);
}
for (const k of ["IPage_1Order50","IPage_1m0Raw48","IPage_2m3Seats48","IPick_2Raw48",
    "IPage_1m2u1Flags","SPage_1m0u1Image","NameTPage_2m2u2Prop16","IPage_1m0u2H","layoutdialog_Page_1",
    "IPage_1m0u2Prop2048","BPage_1m0u1Prop4096","FPage_2m2u2Prop134217728"]) {
    state.bank=new Map(saved);
    assert(state.bank.delete(k),k);
    assert.equal(phase(1),false,k+" should fail preflight");
    verify();
    table.delete("UMS.VerifyError"); table.delete("UMS.Block");
}
state.bank=new Map(saved);
state.bank.set("IPage_1m0Raw48",game.c_triggerControlTypeLabel+2);
assert.equal(phase(1),false,"other type");
table.delete("UMS.Block");
state.bank=new Map(absent);
state.bank.set("IPage_2m0Raw48",game.c_triggerControlTypeImage+2);
assert.equal(phase(1),false,"orphan artwork");
table.delete("UMS.Block");
// A slot can be internally valid but violate the proved 1..n loop.
for (const [from,to] of [[1,0],[1,1]]) {
    state.bank=new Map(saved);
    for (const [name,value] of (from===to ? absent : saved)) {
        if (name.includes("Page_"+from) || name.includes("Pick_"+from))
            state.bank.set(name.replace("_"+from,"_"+to), value);
    }
    assert.equal(phase(1),false,"invalid loop occupancy");
    verify();
}
for (let run=0;run<100;run++) {
    state.swap=run%2===1;
    const previous=state.next;
    mutate();
    apply(saved);
    verify();
    assert.equal(state.next,previous,"surviving windows must keep their IDs");
    mutate();
    apply(absent);
    assert.equal(controls.size,0);
    assert.equal(windows.size,0);
    assert.deepEqual(game.picks,[-1,-1,-1]);
    assert.deepEqual(game.pages,[-1,-1,-1]);
    for (const [key,id] of table) if (key.startsWith(prefix)) assert(id<=0,key);
    if (run%5===0) empty(); // new session, no runtime IDs or journals
    apply(saved);
    verify();
    assert.equal(state.next,previous+10,"one window and four children per slot");
}
console.log("PASS ordered dialogs: 100 rewinds, 20 new sessions, remapped seats, typed properties, draw order, vacancies and damaged banks");
