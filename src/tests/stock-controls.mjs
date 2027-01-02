// Shared stock-control Galaxy VM for property, occupancy and seat tests.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";
import { trackedSource } from "./tracked-source.mjs";

const template = name => readFileSync(
    new URL("../ums_scenario/galaxy/" + name + ".galaxy", import.meta.url), "utf8");
export function stockControls() {
    const windows = new Map(), controls = new Map(), table = new Map();
    const state = {bank: new Map(), next: 0, swap: false};
    function createWindow() {
        windows.set(++state.next, []);
        return state.next;
    }
    function createChild(parent, kind) {
        windows.get(parent).push(++state.next);
        controls.set(state.next, {parent, kind, seat: [null, {}, {}]});
        return state.next;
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
        uxSceneFrozen: false, uxSceneStamp: 0, uxWriteoutHeld55: 0, GameGetMissionTime: () => 0,
        pages: [], picks: [], c_invalidDialogId: -1, c_invalidDialogControlId: -1,
        c_maxPlayers: 3, c_playerTypeUser: 1, c_playerStatusActive: 1,
        libA55E0401_gv_ums_src: 1, libA55E0401_gv_ums_sec: "live",
        uxHeld: false, uxLayoutPending: false, uxUnknown: 0, uxSkipped: 0,
        PlayerType: () => 1, PlayerStatus: () => 1, PlayerGroupSingle: p => [p],
        PlayerGroupHasPlayer: (g, p) => g.includes(p), UMS_GetMappedPlayer: p => state.swap ? 3-p : p,
        IntToString: String, StringToInt: Number, StringWord: (s, i) => s.split(" ")[i-1] ?? "",
        UMSX_BankKeyExists: (_, section, k) => state.bank.has(k),
        libA55E0401_gf_GuiGet: key => state.bank.get(key) ?? "",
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
        game["UMS_Save"+type] = (k,v) => state.bank.set(prefix+k,v);
        game["UMS_Load"+type] = k => state.bank.get(prefix+k) ?? missing;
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
    const constants = [trackedSource, template("StockPosition"), template("PersistentChild50")].join("\n");
    for (const [i,name] of [...new Set(constants.match(/c_triggerControl(?:Property|Type)\w+/g))].entries())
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
        "UMSX_SceneNow UMSX_WriteoutTime UMSX_FadeIO UMSX_FadePayload UMSX_ControlPayload UMSX_UIFlags UMSX_ApplyFlags UMSX_Mismatch",
        "UMSX_ObserveText UMSX_ObserveColor UMSX_ObserveString UMSX_RememberImage UMSX_RememberText",
        "UMSX_ObserveInt UMSX_ObserveFixed UMSX_ObserveBool",
        "UMSX_DialogControlSetPropertyAsInt UMSX_DialogControlSetPropertyAsFixed UMSX_DialogControlSetPropertyAsBool",
        "UMSX_DialogControlSetPropertyAsText UMSX_DialogControlSetPropertyAsColor UMSX_DialogControlSetPropertyAsString",
        "UMSX_DialogControlSetVisible UMSX_DialogControlSetEnabled UMSX_DialogControlSetSize UMSX_DialogControlSetPosition",
        "UMSX_DialogControlHookupStandard UMSX_DialogControlSetFullDialog UMSX_Position UMSX_LayoutKey UMSX_LayoutParent UMSX_Layout UMSX_DeferLayout",
        "UMSX_StandardControl UMSX_Properties UMSX_Appearance UMSX_State UMSX_SeatFlags UMSX_Control"
    ].join(" "));
    load(template("ForgetControl"),"UMSL47_ForgetControl");
    load(template("StockPosition"),"UMSX_StockLayout47 UMSX_CheckStockLayout47 UMSX_StockPosition47 UMSX_CheckStock47");
    load(template("GraphControl49"),"UMSF49_CheckJournal UMSF49_FadeMatches UMSF50_SeatProperties UMSF49_SeatRecord");
    load(template("LiveControl48"),"UMSF48_SaveRaw UMSF48_PrepareRaw");
    load(template("WindowGraph49"),"UMSF49_WindowRecord UMSF49_ResolveWindow");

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
    return {game, windows, controls, table, state, load, template, paint, seat, createWindow, createChild};
}
