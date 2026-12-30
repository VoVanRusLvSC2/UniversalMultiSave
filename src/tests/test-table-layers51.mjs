// Run without arguments for the template fixture, or pass a generated MapScript.galaxy
// to exercise every table in that script and verify its worker hooks. The bank,
// engine objects, ordinary field transport and layout application are simulated.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import vm from "node:vm";

function binding(path, kind = "Control") {
    return "A" + createHash("sha256").update(path + kind).digest("hex").slice(0, 16);
}

function fixture() {
    const read = name => readFileSync(new URL("../ums_scenario/galaxy/" + name + ".galaxy", import.meta.url), "utf8");
    const host = binding("board", "Dialog");
    const peer = binding("windows[2]", "Dialog");
    const columns = ["caption", "valueColumn", "indicator"];
    const step = (name, i) => read("TableStep51")
        .replaceAll("@field", binding(name + "[i0]")).replaceAll("@name", name)
        .replaceAll("@kind", "c_triggerControlType" + (i === 2 ? "Image" : "Label"))
        .replaceAll("@active", i === 2 ? "hasMarker51" : "labels").replaceAll("@viewer", i === 2 ? "row" : "0");
    const headers = ["Label", "Image"].map((kind, i) => read("TableHeader51")
        .replaceAll("@index", String(i)).replaceAll("@kind", "c_triggerControlType" + kind));
    const rows = read("TableRows51")
        .replace("// @headers", headers.join("\n")).replace("// @labels", columns.slice(0, 2).map(step).join("\n"))
        .replaceAll("// @marker", step(columns[2], 2)).replaceAll("@markers", columns[2])
        .replaceAll("@mark", binding(columns[2] + "[i0]")).replaceAll("@width", "6")
        .replaceAll("@shape", "fixture").replaceAll("@key", host);
    const shell = read("PanelShell50")
        .replace("// @rowProof", 'if ((phase==0 || phase==1 || phase==4) && !UMSP51_Table@key(phase,windowId,' +
            ' (phase==1 && UMS_LoadBool(key+"UILive")) || (phase!=1 && owned))) { return false; }')
        .replace("// @reuse", read("PanelRefresh50"))
        .replace("// @before", "if (!UMSP51_Table@key(2,windowId,true)) { UMSL47_DialogDestroy(windowId); return false; }")
        .replace("// @after", "")
        .replace('@alias=UMS_LoadInt(peer+"Nil50");', '$&\n            if (!UMSP51_Table@key(2,0,false)) { return false; }')
        .replaceAll("@key", host).replaceAll("@peer", peer).replaceAll("@host", "board")
        .replaceAll("@alias", "windows[2]").replaceAll("@modal", "true");
    assert.doesNotMatch(rows + shell, /@\w+/);
    return [read("PanelSeats50"), read("TableCell51"), rows, shell].join("\n");
}

const packed = process.argv[2];
const source = (packed ? readFileSync(packed, "utf8") : fixture())
    .replace(/"(?:\\.|[^"\\])*"|\/\/[^\r\n]*|\/\*[\s\S]*?\*\//g, s => s[0] === '"' ? s : " ");
function extract(name) {
    const start = new RegExp("\\b(?:bool|int|string|void)\\s+" + name + "\\s*\\([^()]*\\)\\s*\\{", "g");
    const matches = [...source.matchAll(start)];
    assert.equal(matches.length, 1, "Missing or duplicate " + name);
    const braces = /"(?:\\.|[^"\\])*"|[{}]/g;
    braces.lastIndex = matches[0].index + matches[0][0].length;
    let depth = 1, token;
    while ((token = braces.exec(source))) {
        if (token[0] === "{") depth++;
        if (token[0] === "}" && !--depth) return source.slice(matches[0].index, token.index + 1);
    }
    assert.fail("Unclosed " + name);
}

const compact = body => body.replace(/\s+/g, "");
const helpers = ["UMSP50_Seats", "UMSP50_Overrides", "UMSP50_Placement", "UMSP51_NewCell", "UMSP51_Cell"].map(extract);
const workers = packed && ["UMS_AutoSave", "UMS_AutoCheckFields", "UMS_AutoPrepareFields", "UMSX_Prepare"]
    .map(extract).map(compact);

function verifyHooks(shell, keys) {
    const [save, check, prepare, finish] = workers;
    const calls = [save, check, prepare, prepare, finish].map((body, i) => {
        const call = shell + "(" + i + ")";
        assert.equal(body.split(call).length, 2, "Missing or repeated " + call);
        return body.indexOf(call);
    });
    const layout = finish.indexOf("UMSX_EndLayout();");
    assert.ok(layout >= 0 && layout < calls[4], "Table verified before layout");
    for (const key of keys) {
        const id = JSON.stringify(key);
        assert.ok(save.indexOf(id) > calls[0], "Missing or early save of " + key);
        const pos = prepare.indexOf(id);
        assert.ok(pos > calls[2] && pos < calls[3], "Misplaced projection of " + key);
    }
}

function exercise(host) {
    const shell = "UMSP50_Shell" + host;
    const dialog = extract(shell);
    const table = extract("UMSP51_Table" + host);
    const windowName = compact(dialog).match(/intwindowId=(\w+);/)[1];
    const [, aliases, index] = compact(dialog).match(/intaliasId=(\w+)\[(\d+)\];/);
    const peer = binding(aliases + "[" + index + "]", "Dialog");
    assert.equal(binding(windowName, "Dialog"), host);
    assert.ok(compact(dialog).includes('stringpeer="' + peer + '";'));
    const rows = compact(table);
    const width = Number(rows.match(/while\(row<(\d+)\)/)[1]);
    assert.ok(width >= 3 && width <= 30);
    const columns = [...new Set([...rows.matchAll(/(\w+)\[row\]=c_invalidDialogControlId;/g)].map(m => m[1]))];
    assert.equal(columns.length, 3);
    const keys = columns.map(name => binding(name + "[i0]"));
    for (const key of keys) assert.ok(rows.includes('cell="' + key + '"+"_"+IntToString(row);'));
    const headers = [...rows.matchAll(/id=UMSP51_NewCell\(cell,owner,c_triggerControlType(Image|Label)\);/g)]
        .map(m => m[1] === "Image" ? 1 : 2);
    assert.ok(headers.length > 0 && headers.length <= 8);
    if (packed) verifyHooks(shell, [host, peer, ...keys]);

    // Interpret only the emitted shell, row and seat functions from trusted builds.
    const code = [...helpers, table, dialog].join("\n")
        .replace(/\b(?:int|bool|string)\s+(\w+)\s*\(([^)]*)\)\s*\{/g,
            (_, name, args) => "function " + name + "(" + args.replace(/\b(?:int|bool|string)\s+/g, "") + ") {")
        .replace(/\b(?:int|bool|string)\s+(\w+)/g, "var $1");
    const last = Math.min(3, width - 1);
    const players = [1, last];
    const seats = 1 | (1 << 1) | (1 << last);
    let bank, claims, items, order, next = 200, flip = false;
    const owns = (key, id) => id > 0 && claims[key] === id && !!items[id];
    function claim(key, control, id) {
        assert.equal(!!items[id].owner, control);
        claims[key] = id;
        items[id].key = key;
        order.push(key);
        return id;
    }
    function create(owner, kind) {
        items[++next] = { owner, kind };
        return next;
    }
    function destroy(owner) {
        for (const [id, control] of Object.entries(items)) {
            if (+id === owner || control.owner === owner) delete items[id];
        }
    }
    function transport(key, id, control, save) {
        if (!save) return;
        bank[key + "UILive"] = id > 0;
        if (id <= 0) return;
        const image = items[id].kind === 1;
        bank[key + "Seats48"] = seats;
        for (const p of players) {
            const visible = !key.startsWith(keys[2] + "_") || key === keys[2] + "_" + p;
            const data = {
                Type: items[id].kind + 1, Prop: image ? 7168 : 67109136, W: 200, H: 20,
                HasW: true, HasC: true, HasT: true, HasImage: image, pos: "1 0 0 0", Flags: visible ? 15 : 14
            };
            for (const [suffix, value] of Object.entries(data)) bank[key + "u" + p + suffix] = value;
        }
    }
    const map = p => flip && p === 1 ? last : flip && p === last ? 1 : p;
    const copy = (id, p, suffix) => bank[items[id].key + "u" + map(p) + suffix];
    function data(_, path) {
        const [, id, p, suffix] = path.match(/^UMS\.ui\.(\d+)\.(\d+)(.*)$/);
        if (suffix === "V" || suffix === "E") return !!(copy(id, +p, "Flags") & (suffix === "V" ? 1 : 4));
        return copy(id, +p, suffix === "layout" ? "pos" : suffix) ?? 0;
    }
    const ctx = {
        [windowName]: -1, [aliases]: [], ["UMSP50_New" + host]: false,
        c_maxPlayers: Math.max(width, 5), c_playerTypeUser: 1, c_playerStatusActive: 1,
        c_triggerControlTypeImage: 1, c_triggerControlTypeLabel: 2, c_invalidDialogControlId: -1,
        UMSL47_Epoch: key => claims[key.slice("UMS47.slot.".length)] || 0,
        UMSL47_Owns: (key, _, id) => owns(key, id),
        UMSL48_OwnsChild: (key, id, owner) => owns(key, id) && items[id].owner === owner,
        UMSL47_ChildLive: (id, owner) => items[id]?.owner === owner,
        UMSL47_DialogLive: id => !!items[id], UMSL47_Claim: claim, UMSL47_RegisterControl: id => id,
        UMSL47_DialogCreate: () => create(0, 0), UMSL47_DialogDestroy: destroy, UMSX_DialogControlCreate: create,
        DialogControlGetType: id => items[id].kind, DialogControlGetDialog: id => items[id].owner,
        UMS_SaveInt: (k, v) => bank[k] = v, UMS_SaveString: (k, v) => bank[k] = v,
        UMS_LoadInt: k => bank[k] ?? 0, UMS_LoadBool: k => bank[k] ?? false,
        UMS_LoadReal: k => bank[k] ?? 0, UMS_LoadString: k => bank[k] ?? "", UMS_LoadColor: k => bank[k] ?? 0,
        IntToString: String, libA55E0401_gv_ums_src: 0, libA55E0401_gv_ums_sec: 0,
        UMSX_BankKeyExists: (_, __, k) => Object.hasOwn(bank, k.slice(k.startsWith("NameT") ? 5 : 1)),
        UMSL47_Widget: transport, UMSX_LayoutKey: (id, p) => "UMS.ui." + id + "." + p + "layout",
        UMSX_FadePayload: () => true, UMSX_ControlPayload: () => true, DataTableSetString: () => {},
        UMS_GetMappedPlayer: map, PlayerType: () => 1, PlayerStatus: () => 1, UMSX_TableKey: x => x,
        UMSX_UIFlags: (id, p) => copy(id, p, "Flags"), DataTableValueExists: () => true,
        DataTableGetInt: data, DataTableGetColor: data, DataTableGetString: (...a) => data(...a) || "",
        DataTableGetBool: (...a) => !!data(...a), UMSX_OverlayIndex: () => 0,
        UMSX_WindowVisibility: (_, __, p) => map(p) === last, DialogIsOffscreen: () => false,
        DialogIsModal: () => true, DialogIsFullscreen: () => false, DialogGetRelativeDialog: () => 0,
        DialogGetChannel: () => 0, DialogGetRenderPriority: () => 0, DialogGetImage: () => "",
        DialogGetTransparency: () => 0, DialogGetWidth: () => 300, DialogGetHeight: () => 100,
        DialogGetAnchor: () => 0, DialogGetOffsetX: () => 0, DialogGetOffsetY: () => 0,
        DialogIsEnabled: () => true, DialogIsImageVisible: () => false
    };
    vm.runInNewContext(code, ctx, { timeout: 1000, contextCodeGeneration: { strings: false, wasm: false } });
    const phase = ctx[shell];
    function reset() {
        claims = {};
        items = {};
        order = [];
        ctx[windowName] = ctx[aliases][index] = -1;
        for (const col of columns) ctx[col] = Array(width).fill(-1);
    }
    function publish(mode) {
        reset();
        bank = {};
        if (mode) {
            const owner = claim(host, false, create(0, 0));
            ctx[windowName] = ctx[aliases][index] = claims[peer] = owner;
            headers.forEach((kind, i) => claim(host + "H" + mode + "_" + i, true, create(owner, kind)));
            const emit = (c, row) => {
                ctx[columns[c]][row] = claim(keys[c] + "_" + row, true, create(owner, c === 2 ? 1 : 2));
            };
            for (const row of mode === 1 ? players : [1, 2]) {
                emit(0, row);
                emit(1, row);
                if (mode === 1) emit(2, row);
            }
            if (mode === 2) for (const row of players) emit(2, row);
        }
        const surface = {
            UILive: !!mode, Seats47: seats, UID47: 3, surfmode: 1, surfw: 300, surfh: 100, surfa: 0, surfx: 0,
            surfy: 0, surfalpha: 0, surfimg: "", surftitle: "", surfChannel: "0 2", surfOrder: "0",
            show1: false, ["show" + last]: true
        };
        for (const key of [host, peer]) {
            for (const [suffix, value] of Object.entries(surface)) bank[key + suffix] = value;
        }
        assert.equal(phase(0), true);
        columns.forEach((name, c) => ctx[name].forEach((id, i) => transport(keys[c] + "_" + i, id, true, true)));
        assert.equal(phase(1), true);
        return { saved: { ...bank }, expected: mode ? [host, peer, ...order.slice(1)] : [] };
    }

    const snapshots = [0, 1, 2].map(publish);
    for (const mode of [1, 2]) {
        const { saved } = snapshots[mode];
        const before = structuredClone(items);
        const watermark = next;
        for (const corrupt of [
            b => b[host + "Rows51"]++, b => b[host + "Mode51"]++,
            b => b[peer + "surfChannel"] = "0 1", b => delete b[peer + "show" + last],
            b => delete b[host + "H" + mode + "_0u1HasW"], b => b[keys[1] + "_1UILive"] = false,
            b => b[keys[2] + "_1u" + last + "Flags"] = 15, b => delete b[keys[1] + "_1u1Prop"],
            b => b[keys[0] + "_1u1Type"] = 2, b => b[keys[2] + "_" + last + "u4Type"] = 3
        ]) {
            bank = { ...saved };
            corrupt(bank);
            assert.equal(phase(1), false, String(corrupt));
            assert.equal(next, watermark);
            assert.deepEqual(items, before);
        }
    }

    // Repeat across empty contexts, reused live dialogs and layout changes.
    for (let i = 0; i < 100; ++i) {
        const mode = [1, 2, 0, 1, 1, 2, 2, 0, 2, 1][i % 10];
        const { saved, expected } = snapshots[mode];
        flip = !!(i % 2);
        bank = { ...saved };
        if (i % 5 === 0) reset();
        const prior = ctx[windowName];
        order = [];
        for (const pass of [1, 2, 3, 4]) assert.equal(phase(pass), true, "Pass " + pass + " mode " + mode);
        const owner = ctx[windowName];
        assert.equal(owner, ctx[aliases][index]);
        assert.deepEqual(order, expected);
        assert.equal(Object.keys(items).length, mode ? headers.length + 7 : 0);
        if (!mode) {
            for (const col of columns) assert.ok(ctx[col].every(id => id === -1));
            continue;
        }
        assert.notEqual(owner, prior);
        ctx[aliases][index] = -1;
        assert.equal(phase(4), false);
        ctx[aliases][index] = owner;
        const id = ctx[columns[2]][last];
        items[id].owner = -1;
        assert.equal(phase(4), false);
        items[id].owner = owner;
        const old = ctx[columns[1]][1];
        ctx[columns[1]][1] = ctx[columns[0]][1];
        assert.equal(phase(4), false);
        ctx[columns[1]][1] = old;
        assert.equal(phase(4), true);
    }
    console.log("PASS", host, packed ? "packed" : "fixture", "100 restores, 20 corruptions rejected");
}

const tables = [...source.matchAll(/\bbool\s+UMSP51_Table(A[0-9a-f]{16})\s*\([^()]*\)\s*\{/g)];
assert.ok(tables.length, "No variant tables found");
for (const [, host] of tables) exercise(host);
