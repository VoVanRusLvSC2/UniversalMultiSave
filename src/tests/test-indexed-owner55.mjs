// Exercise the emitted selectors and Galaxy checkpoint functions together.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stockControls } from "./stock-controls.mjs";
import { trackedSource } from "./tracked-source.mjs";

const { game, state, controls, seat, createChild, createWindow, paint, template, load } = stockControls();
const source = process.argv[2] ? readFileSync(process.argv[2], "utf8") : [
    template("PersistentChild50"), template("LiveOwner"),
    `int UMSF55_OwnerExample(int index) {
    if (index==1) { return dashboard.frame; }
    if (index==2) { return popups[3]; }
    return c_invalidDialogId;
}
int UMSF50_KindExample(int index) {
    if (index==1) { return c_triggerControlTypeButton; }
    if (index==2) { return c_triggerControlTypeButton; }
    return -1;
}`
].join("\n");
const selectors = [...source.matchAll(/^int UMSF55_Owner(\w+)\(int index\) \{([^]*?)^}/gm)];
assert(selectors.length);
let now = 0;
const fades = [];
Object.assign(game, {
    UMSX_TableKey: k => k, uxReplayed: 0, GameGetMissionTime: () => now,
    DialogControlFadeTransparency(id, pg, duration, target) { fades.push([id, pg[0], duration, target]); }
});
load(trackedSource, "UMSX_MarkFade UMSX_FadeValue UMSX_Fade");
load(source, "UMSF50_PersistentChild UMSF48_LiveOwner");
for (const [, suffix, body] of selectors) {
    const owner = "UMSF55_Owner" + suffix, kind = "UMSF50_Kind" + suffix;
    load(source, owner + " " + kind);
    const routes = new Map();
    for (const [, i, expression] of body.matchAll(/if \(index==(\d+)\) \{ return ([\w.[\]]+); }/g)) {
        const [root, member, idx] = expression.match(/^(\w+)(?:\.(\w+)|\[(\d+)\])?$/).slice(1);
        routes.set(+i, {root, member: member ?? idx});
    }
    assert(routes.size >= 2);
    const width = Math.max(9, Math.max(...routes.keys()) + 1);
    const ids = Array(width).fill(-1);
    const [first, second] = routes.keys();
    const key = i => suffix + "_" + i;
    const run = (phase, i) => game.UMSF50_PersistentChild(key(i), ids[i], game[owner](i), game[kind](i), phase);
    function start() {
        const parents = new Map();
        for (const [i, {root, member}] of routes) {
            const path = JSON.stringify([root, member]);
            if (!parents.has(path)) parents.set(path, createWindow());
            const window = parents.get(path);
            if (member === undefined) game[root] = window;
            else (game[root] ??= {})[member] = window;
            ids[i] = createChild(window, game.c_triggerControlTypeButton);
            assert.equal(game[owner](i), window);
        }
    }
    start();
    for (const i of ids.keys()) {
        const id = ids[i];
        if (id > 0) {
            paint(id, 1, "", 0, false);
            paint(id, 2, "second", 9, true);
            game.UMSX_Fade(id, [1], 4, 100);
        }
    }
    now = 1;
    for (const i of ids.keys()) {
        assert(run(0, i));
        if (ids[i] > 0) {
            game.UMSX_StockPosition47(ids[i]);
            game.UMSX_Control(key(i), ids[i], true);
        }
    }
    const snapshot = new Map(state.bank);
    for (let cycle = 0; cycle < 100; cycle++) {
        if (cycle % 10 === 5) start();
        state.swap = cycle % 2 !== 0;
        now += 10;
        fades.length = 0;
        for (const i of routes.keys()) {
            paint(ids[i], 1, "future", 27, true);
            paint(ids[i], 2, "other", 35, false);
        }
        for (const i of ids.keys()) assert(run(1, i));
        for (const i of routes.keys()) {
            assert(game.UMSF48_LiveOwner(key(i), ids[i], game[owner](i), false));
            game.UMSX_Control(key(i), ids[i], false);
            const player = state.swap ? 2 : 1;
            assert.equal(seat(ids[i], player).Visible, false);
            assert.equal(seat(ids[i], player).Enabled, true);
            assert.equal(seat(ids[i], 3-player).Visible, true);
            assert(fades.some(([id, p, left, target]) => id===ids[i] && p===player && left===3 && target===100));
        }
        for (const i of ids.keys()) assert(run(2, i));
        assert.deepEqual(state.bank, snapshot);
    }
    const other = [...routes.keys()].find(i => game[owner](i) !== game[owner](first));
    assert.notEqual(other, undefined);
    const child = controls.get(ids[first]);
    child.parent = game[owner](other);
    for (const phase of [0, 1, 2]) assert.equal(run(phase, first), false);
    child.parent = game[owner](first);
    const vacant = ids.indexOf(-1);
    if (vacant >= 0) {
        ids[vacant] = ids[second];
        assert.equal(run(1, vacant), false);
    }
    state.bank.delete("I"+key(first)+"Child");
    assert.equal(run(1, first), false);
}
console.log("PASS indexed parents, 100 restores, seat swaps, fresh handles, fades and invalid owners");
