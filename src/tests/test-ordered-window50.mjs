// Execute the ordered templates and the mod's real stock-control codecs.
// IDs, player groups, typed bank cells and game getters stand in for SC2.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
import { trackedSource } from "./tracked-source.mjs";

const template = name => readFileSync(
    new URL("../ums_scenario/galaxy/" + name + ".galaxy", import.meta.url), "utf8");
const windows = new Map(), controls = new Map(), table = new Map();
let bank = new Map(), next = 0, swap = false;
function createWindow() {
    windows.set(++next, []);
    return next;
}
function createChild(parent, kind) {
    windows.get(parent).push(++next);
    controls.set(next, {parent, kind, seat: [null, {}, {}]});
    return next;
}
function destroy(parent) {
    for (const id of windows.get(parent)) assert(controls.delete(id));
    assert(windows.delete(parent));
}
const seat = (id, p) => controls.get(id).seat[p];
const property = (id, key, group, value) => {
    for (const p of group) seat(id, p)[key] = value;
};
const game = vm.createContext({
    pages: [], picks: [], c_invalidDialogId: -1, c_invalidDialogControlId: -1,
    c_maxPlayers: 3, c_playerTypeUser: 1, c_playerStatusActive: 1,
    libA55E0401_gv_ums_src: 1, libA55E0401_gv_ums_sec: "live",
    uxHeld: false, uxLayoutPending: false, uxUnknown: 0, uxSkipped: 0,
    PlayerType: () => 1, PlayerStatus: () => 1, PlayerGroupSingle: p => [p],
    PlayerGroupHasPlayer: (g, p) => g.includes(p), UMS_GetMappedPlayer: p => swap ? 3-p : p,
    IntToString: String, StringToInt: Number, StringWord: (s, i) => s.split(" ")[i-1] ?? "",
    UMSX_BankKeyExists: (_, section, k) => bank.has(k),
    libA55E0401_gf_GuiGet: key => bank.get(key) ?? "",
    DataTableValueExists: (_, k) => table.has(k),
    DataTableValueRemove: (_, k) => table.delete(k),
    StringSub: (s,first,last) => s.slice(first-1,last), StringLength: s => s.length,
    StringFind: (s,part) => s.indexOf(part)+1, PlayerGroupAll: () => [1,2],
    DialogCreate(...args) {
        assert.deepEqual(args,[320,240,4,-35,7,true]);
        return createWindow();
    },
    DialogIsModal: id => windows.has(id), DialogDestroy: destroy, UMSX_DialogDestroy: destroy,
    DialogSetVisible(id,players,v) { assert(windows.has(id)); assert.equal(v,false); },
    UMSX_DialogControlCreate: createChild, UMS_RegisterControl() {}, UMS_RegisterDialog() {},
    DialogIsFullscreen: () => false, DialogGetRelativeDialog: () => 0,
    DialogControlGetType: id => controls.get(id).kind,
    DialogControlGetPropertyAsInt: (id,key,p) => seat(id,p)[key],
    DialogControlGetDialog: id => controls.get(id).parent,
    DialogControlGetRelativeControl: () => 0,
    DialogControlIsFullDialog: (id,p) => seat(id,p).full,
    DialogControlSetFullDialog: (id,g,v) => property(id,"full",g,v),
    DialogControlSetSize(id,g,w,h) { property(id,"Width",g,w); property(id,"Height",g,h); },
    DialogControlSetPosition(id,g,a,x,y) {
        property(id,"Anchor",g,a); property(id,"OffsetX",g,x); property(id,"OffsetY",g,y);
    }
});
for (const [type,prefix,missing] of [
    ["String","S",""], ["Text","NameT",""], ["Int","I",0], ["Bool","B",false],
    ["Color","C",0], ["Real","F",0]
]) {
    game["UMS_Save"+type] = (k,v) => bank.set(prefix+k,v);
    game["UMS_Load"+type] = k => bank.get(prefix+k) ?? missing;
    const native = type === "Real" ? "Fixed" : type;
    game["DataTableSet"+native] = (_,k,v) => table.set(k,v);
    game["DataTableGet"+native] = (_,k) => table.get(k) ?? missing;
    game["DialogControlSetPropertyAs"+native] = property;
}
for (const field of ["Width","Height","Anchor","OffsetX","OffsetY"])
    game["DialogControlGet"+field] = (id,p) => seat(id,p)[field];
for (const flag of ["Visible","Enabled"]) {
    game["DialogControlSet"+flag] = (id,g,v) => property(id,flag,g,v);
    game["DialogControlIs"+flag] = (id,p) => seat(id,p)[flag];
}
for (const [i,name] of [...new Set(trackedSource.match(/c_triggerControl(?:Property|Type)\w+/g))].entries())
    game[name] = i+1;

function load(src, names) {
    for (const name of names.split(/\s+/)) {
        const raw = src.match(new RegExp("^\\w+ "+name+"\\([^)]*\\)\\s*\\{[^]*?^}", "m"))?.[0];
        assert(raw, name);
        const code = raw.replace(/^\w+ (\w+)\(([^)]*)\)/,
            (_,fn,args) => "function "+fn+"("+args.replace(/\w+ (\w+)/g,"$1")+")")
            .replace(/^(\s*)string (\w+);$/gm,'$1let $2="";')
            .replace(/^(\s*)(int|fixed|bool|color|playergroup|string|text) /gm,"$1let ");
        vm.runInContext(code, game, {filename: name});
    }
}
load(trackedSource, [
    "UMSX_FadeIO UMSX_FadePayload UMSX_ControlPayload UMSX_UIFlags UMSX_ApplyFlags UMSX_Mismatch",
    "UMSX_ObserveText UMSX_ObserveColor UMSX_ObserveString UMSX_RememberImage UMSX_RememberText",
    "UMSX_ObserveInt UMSX_ObserveFixed UMSX_ObserveBool",
    "UMSX_DialogControlSetPropertyAsInt UMSX_DialogControlSetPropertyAsFixed UMSX_DialogControlSetPropertyAsBool",
    "UMSX_DialogControlSetPropertyAsText UMSX_DialogControlSetPropertyAsColor UMSX_DialogControlSetPropertyAsString",
    "UMSX_DialogControlSetVisible UMSX_DialogControlSetEnabled UMSX_DialogControlSetSize UMSX_DialogControlSetPosition",
    "UMSX_DialogControlSetFullDialog UMSX_Position UMSX_LayoutKey UMSX_LayoutParent UMSX_Layout UMSX_DeferLayout",
    "UMSX_StandardControl UMSX_Properties UMSX_Appearance UMSX_State UMSX_SeatFlags UMSX_Control"
].join(" "));
load(template("ForgetControl"),"UMSL47_ForgetControl");
load(template("StockPosition"),"UMSX_StockPosition47 UMSX_CheckStock47");
load(template("GraphControl49"),"UMSF49_CheckJournal UMSF49_FadeMatches UMSF50_SeatProperties UMSF49_SeatRecord");
load(template("LiveControl48"),"UMSF48_SaveRaw UMSF48_PrepareRaw");
load(template("WindowGraph49"),"UMSF49_WindowRecord UMSF49_ResolveWindow");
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
    .replaceAll("@count",String(order.length)).replaceAll("@width","3")
    .replaceAll("@owner","pages[umsOrderedIndex]").replaceAll("@key","Page")
    .replaceAll("@address",'"Page_"+IntToString(umsOrderedIndex)').replaceAll("@children",children),
    "UMSF50_OrderedPage");
const phase = step => game.UMSF50_OrderedPage(step);
function empty() {
    table.clear(); windows.clear(); controls.clear();
    game.pages = [-1,-1,-1]; game.picks = [-1,-1,-1];
}
function paint(id, p, title, offset, visible) {
    const pg=[p];
    const type = game.DialogControlGetType(id);
    game.UMSX_DialogControlSetSize(id,pg,120+offset,56+p);
    game.UMSX_DialogControlSetPosition(id,pg,4,offset,-offset);
    game.UMSX_DialogControlSetFullDialog(id,pg,false);
    game.UMSX_DialogControlSetVisible(id,pg,visible);
    game.UMSX_DialogControlSetEnabled(id,pg,!visible);
    game.UMSX_DialogControlSetPropertyAsColor(id,game.c_triggerControlPropertyColor,pg,20+p+offset);
    game.UMSX_DialogControlSetPropertyAsText(id,game.c_triggerControlPropertyTooltip,pg,"help"+offset);
    if (type===game.c_triggerControlTypeImage) {
        game.UMSX_DialogControlSetPropertyAsString(id,game.c_triggerControlPropertyImage,pg,title);
        game.UMSX_DialogControlSetPropertyAsInt(id,game.c_triggerControlPropertyImageType,pg,visible?1:0);
        game.UMSX_DialogControlSetPropertyAsInt(id,game.c_triggerControlPropertyBlendMode,pg,visible?0:1);
        game.UMSX_DialogControlSetPropertyAsBool(id,game.c_triggerControlPropertyTiled,pg,visible);
    } else {
        game.UMSX_DialogControlSetPropertyAsString(id,game.c_triggerControlPropertyStyle,pg,"font"+offset);
        game.UMSX_DialogControlSetPropertyAsText(id,game.c_triggerControlPropertyText,pg,title);
        if (type===game.c_triggerControlTypeLabel) {
            game.UMSX_DialogControlSetPropertyAsBool(id,game.c_triggerControlPropertyTextWriteout,pg,visible);
            game.UMSX_DialogControlSetPropertyAsFixed(id,game.c_triggerControlPropertyTextWriteoutDuration,pg,visible?4:0);
        }
    }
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
    bank=new Map();
    for (const i of slots) {
        const key="Page_"+i, id=game.picks[i], owner=game.pages[i];
        game.UMS_SaveBool(key+"Live",owner>0);
        if (owner>0) {
            bank.set("layoutdialog_"+key,"0 absolute");
            bank.set("dialog_"+key,"6 0 320 240 4 -35 7 0.75 1 0 0 0 1 1");
            bank.set("NameUIdialog_"+key,"");
            bank.set("imgdialog_"+key,"");
        }
        assert(game.UMSF48_SaveRaw("Pick_"+i,id,owner,game.c_triggerControlTypeButton));
        if (id>0) {
            game.UMSX_StockPosition47(id);
            game.UMSX_Control("Pick_"+i,id,true);
        }
    }
    assert(phase(0),table.get("UMS.Block"));
    return bank;
}
function apply(saved) {
    bank=saved;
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
    bank=new Map(saved);
    assert(bank.delete(k),k);
    assert.equal(phase(1),false,k+" should fail preflight");
    verify();
    table.delete("UMS.VerifyError"); table.delete("UMS.Block");
}
bank=new Map(saved);
bank.set("IPage_1m0Raw48",game.c_triggerControlTypeLabel+2);
assert.equal(phase(1),false,"other type");
table.delete("UMS.Block");
bank=new Map(absent);
bank.set("IPage_2m0Raw48",game.c_triggerControlTypeImage+2);
assert.equal(phase(1),false,"orphan artwork");
table.delete("UMS.Block");
// A slot can be internally valid but violate the proved 1..n loop.
for (const [from,to] of [[1,0],[1,1]]) {
    bank=new Map(saved);
    for (const [name,value] of (from===to ? absent : saved)) {
        if (name.includes("Page_"+from) || name.includes("Pick_"+from))
            bank.set(name.replace("_"+from,"_"+to), value);
    }
    assert.equal(phase(1),false,"invalid loop occupancy");
    verify();
}
for (let run=0;run<100;run++) {
    swap=run%2===1;
    const previous=next;
    mutate();
    apply(saved);
    verify();
    assert.equal(next,previous,"surviving windows must keep their IDs");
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
    assert.equal(next,previous+10,"one window and four children per slot");
}
console.log("PASS ordered dialogs: 100 rewinds, 20 new sessions, remapped seats, typed properties, draw order, vacancies and damaged banks");
