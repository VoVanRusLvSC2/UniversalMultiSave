// Exercise the same marker journal, preflight, transfer and UMS_PingState
// used in the map. Only native handles, bank storage and game time are fake.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const read = file => readFileSync(new URL("../" + file + ".galaxy", import.meta.url), "utf8")
    .replaceAll("\r", "");
const template = name => read("ums_scenario/galaxy/" + name);
const mod = read("mod/Core") + "\n" + read("mod/Values");
const codecs = [
    "ums_unitToken", "ums_decodeUnit", "UMS_LoadUnit", "UMS_PingState",
    ...["Int", "Bool", "Real", "Point", "Text", "Color"].flatMap(t => ["UMS_Save" + t, "UMS_Load" + t])
].map(name => {
    const fn = mod.match(new RegExp("^\\w+ " + name + "\\([^)]*\\) (?:\\{[^\\n]*\\}|\\{[^]*?^\\})", "m"));
    assert(fn, name);
    return fn[0];
}).join("\n");

const parts = Object.fromEntries(template("MarkerTransfer50").split("\n// @").slice(1)
    .map(s => [s.slice(0, s.indexOf("\n")), s.slice(s.indexOf("\n") + 1)]));
const span = 524287;
const slots = [0, 1].map(i => ({id: i + 1, field: "gv_signals[" + i + "]",
    key: "Signal" + i, span, model: '"Signal"', free: false}));

// Bind the template parameters for two cells, with one left vacant.
function program() {
    const functions = [codecs, template("BankNumbers50").replaceAll("@prefix", "UMSR_Marker")];
    const save = [], load = [], checks = [];
    for (const slot of slots) {
        const fill = text => text.replace(/@(field|key|id|model|span|free)/g, (_, name) => slot[name]);
        for (const name of ["MarkerClock50", "MarkerSeries50", "MarkerSeriesIO50", "MarkerSeriesCheck50"])
            functions.push(fill(template(name)));
        for (const name of ["check", "clock", "history"]) checks.push(fill(parts[name]));
        save.push(fill(parts.saveHistory), fill(template("MarkerClockSave50")));
        const guards = template("MarkerClockRestore50") + template("CheckFreeMarker")
            .replace("Persistent marker mismatch", "Timed marker mismatch");
        const restore = template("PingRestore")
            .replace("@create", 'PingCreate(PlayerGroupAll(),@model,UMS_LoadPoint("@key"),UMS_LoadColor("@key"),@span);')
            .replace("        if (PingGetUnit(@field)!=", guards + "\n$&");
        load.push(fill(parts.loadHistory), fill(parts.expire), fill(restore), fill(parts.empty));
    }
    functions.push(parts.transfer.replace("@save", save.join("\n")).replace("@load", load.join("\n")),
        template("PingPreflight").replace("// @history", "").replace("@checks", checks.join("\n")));
    const source = functions.join("\n");
    assert.doesNotMatch(source, /@\w+/);
    return new vm.Script(source
        .replace(/^\w+ (\w+)\(([^)]*)\) \{/gm, (_, name, args) =>
            "function " + name + "(" + args.replace(/\w+ (\w+)/g, "$1") + ") {")
        .replace(/^(?:int|fixed) (\w+);/gm, "let $1=0;")
        .replace(/^( +)(?:bool|int|string|fixed|unit|point|color|playergroup) /gm, "$1let "),
        {filename: "timed-marker-array.galaxy"});
}
const compiled = program();
const bank = new Map();
const get = k => bank.get(k) ?? "";
const word = (s, i) => s.split(" ")[i - 1] ?? "";

function world() {
    const table = new Map(), pings = new Map();
    const units = [null, {id: 1}, {id: 2}, {id: 3}];
    let serial = 0;
    function ping(id) {
        const p = pings.get(id);
        assert(p && p.expires > game.now, "access to missing or expired marker " + id);
        return p;
    }
    const game = vm.createContext({
        now: 0, gv_signals: [-1, -1], c_invalidPingId: -1,
        ums_src: bank, ums_sec: "save", ums_saving: false, ums_writeFailed: false, ums_badReferences: 0,
        libA55E0401_gv_ums_src: bank, libA55E0401_gv_ums_sec: "save",
        libA55E0401_gf_GuiGet: get, libA55E0401_gf_GuiInt: k => k === "count" ? units.length - 1 : 0,
        UMSX_BankKeyExists: (b, _, k) => b.has(k),
        UMSX_BankValueSetFromText: (b, _, k, v) => b.set(k, v),
        UMSX_BankValueGetAsText: (b, _, k) => b.get(k),
        DataTableValueExists: (_, k) => table.has(k), DataTableValueRemove: (_, k) => table.delete(k),
        DataTableSetString: (_, k, v) => { game[k] = v; },
        ums_put: (k, v) => bank.set(k, v), ums_get: get, ums_int: k => Number(get(k)),
        ums_number: Number, ums_num: String, ums_real: Number, ums_fix: String, ums_bit: b => b ? "1" : "0",
        ums_uid: u => u?.id ?? 0, ums_ref: i => units[i] ?? null, ums_mask: g => g, ums_fromMask: m => m,
        ums_pos: p => p.slice(0, 2).join(" "), ums_pt: s => s.split(" ").slice(0, 2).map(Number),
        ums_f: (s, i) => Number(word(s, i)), IntToString: String, StringToInt: Number, StringWord: word,
        StringSub: (s, a, b) => s.slice(a - 1, b), StringLength: s => s.length,
        StringFind: (s, part) => s.indexOf(part) + 1,
        PointGetX: p => p[0], PointGetY: p => p[1], PointGetHeight: p => p[2], PointGetFacing: p => p[3],
        PointSetHeight: (p, h) => { p[2] = h; }, PointSetFacing: (p, f) => { p[3] = f; },
        ColorWithAlpha: (...v) => v, ColorGetComponent: (c, i) => c[i],
        PlayerGroupAll: () => 7, GameGetMissionTime: () => game.now,
        PingCreate(group, model, pos, color, duration) {
            assert.equal(model, "Signal");
            pings.set(++serial, {PlayerGroup: group, Position: pos, Color: color, Unit: null,
                Duration: duration, expires: game.now + duration});
            return serial;
        },
        PingDestroy(id) { ping(id); pings.delete(id); }
    });
    for (const kind of ["Int", "Fixed"]) {
        game["DataTableGet" + kind] = (_, k) => table.get(k) ?? 0;
        game["DataTableSet" + kind] = (_, k, v) => table.set(k, v);
    }
    for (const key of ["Position", "Unit", "Color", "PlayerGroup", "Tooltip", "Depth", "Scale",
        "Rotation", "Visible", "Duration"]) {
        game[(key === "Visible" ? "PingIs" : "PingGet") + key] = id => ping(id)[key];
        game["PingSet" + key] = (id, value) => {
            const p = ping(id);
            p[key] = value;
            if (key === "Duration") p.expires = game.now + value;
        };
    }
    compiled.runInContext(game);
    function publish(index) {
        const id = game.PingCreate(index, "Signal", [index, 20, 0, 90], [1, 0, 0, 0.5], span);
        Object.assign(ping(id), {Unit: units[index], Tooltip: "Unit " + index, Visible: index === 2,
            Depth: index, Scale: 2, Rotation: 90});
        game.gv_signals[1] = game.UMSM50_PublishSignal1(game.gv_signals[1], id, span);
    }
    function save() {
        bank.clear();
        game.ums_saving = true;
        game.UMSR_SavePings();
        game.ums_saving = false;
        assert.equal(game.ums_writeFailed, false);
        assert.equal(game["UMS.Block"], undefined);
    }
    return {game, ping, pings, publish, save, table, units};
}

const {game, ping, pings, publish, save, table, units} = world();
publish(1);
game.now = 5;
publish(2);
game.now = 15;
save();
assert.equal(get("ISignal1Older"), "1");
assert.equal(get("RSignal1Old1"), "1");
assert.equal(get("RSignal1"), "2");
for (let i = 0; i < 100; ++i) {
    game.now += 1;
    publish(3);
    const future = game.gv_signals[1];
    // Unit indices are stable across restores, native objects are fresh.
    units[1] = {id: 1};
    units[2] = {id: 2};
    assert.equal(game.UMSR_CheckMarkers(false, true), true);
    game.UMSR_LoadPings();
    assert.equal(game["UMS.VerifyError"], undefined);
    assert.equal(game["UMS.FieldReport"], undefined);
    assert.equal(game.gv_signals[0], -1);
    assert(!pings.has(future));
    assert.equal(pings.size, 2);
    assert.equal(table.size, 4);
    const active = game.gv_signals[1];
    const old = game.UMSM50_ResolveSignal1(1, active);
    assert(old < active);
    for (const [id, index, left] of [[old, 1, span - 15], [active, 2, span - 10]]) {
        const p = ping(id);
        assert.equal(p.Unit, units[index]);
        assert.equal(p.Duration, left);
        assert.equal(p.Tooltip, "Unit " + index);
        assert.equal(p.PlayerGroup, index);
        assert.equal(p.Visible, index === 2);
        assert.deepEqual(p.Position, [index, 20, 0, 90]);
    }
}

// Invalid bank data must stop preflight before native handles are touched.
for (const [key, bad] of [["RSignal1Old1", "0"], ["BSignal1Attached", "0"],
    ["ISignal1Old1Serial", "2"], ["FSignal1Old1Remaining", "0"]]) {
    const before = get(key);
    bank.set(key, bad);
    assert.equal(game.UMSR_CheckMarkers(false, true), false, key);
    bank.set(key, before);
}
for (const [index, expected] of [[1, /Marker history mismatch/], [2, /Marker target missing/]]) {
    const fresh = world();
    fresh.units[index] = null;
    assert.equal(fresh.game.UMSR_CheckMarkers(false, true), true);
    fresh.game.UMSR_LoadPings();
    assert.match(fresh.game["UMS.VerifyError"], expected);
}

// Simulate getters reporting a rejected native write. Both the active
// marker and a displaced marker need a hard verification failure.
for (const [setter, index, value, expected] of [
    ["Unit", 1, null, /Marker history mismatch/],
    ["Unit", 2, null, /Marker attachment or visibility mismatch/],
    ["Scale", 1, 0, /Marker history mismatch/],
    ["Scale", 2, 0, /Timed marker mismatch/]
]) {
    const {game, ping} = world();
    const write = game["PingSet" + setter];
    game["PingSet" + setter] = (id, desired) =>
        write(id, ping(id).Position[0] === index ? value : desired);
    game.UMSR_LoadPings();
    assert.match(game["UMS.VerifyError"], expected);
}

// The first generation expires while the second still has five seconds.
const fresh = world();
fresh.game.UMSR_LoadPings();
fresh.game.now = span - 15;
fresh.save();
assert.equal(get("ISignal1Older"), "0");
assert.equal(get("FSignal1Remaining"), "5");
fresh.game.UMSR_LoadPings();
assert.equal(fresh.table.size, 0);
assert.equal(fresh.ping(fresh.game.gv_signals[1]).Duration, 5);
console.log("PASS 100 timed marker array restores, remapped units, displaced expiry and damaged records");
