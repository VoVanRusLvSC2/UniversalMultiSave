// Run the authored Galaxy guard, or check its linked copy in a MapScript
// supplied as a file or on stdin (-). The registry and engine are mocked.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

function helper(source) {
    const matches = source.replaceAll("\r", "").match(/^bool UMSF52_ExistingOwner\([^]*?^\}/gm);
    assert.equal(matches?.length, 1, "expected exactly one owner guard");
    return matches[0];
}

const template = helper(readFileSync(new URL("../ums_scenario/galaxy/ExistingOwner52.galaxy",
    import.meta.url), "utf8"));
let body = template;
if (process.argv[2]) {
    body = helper(readFileSync(process.argv[2] === "-" ? 0 : process.argv[2], "utf8"));
    // The linker qualifies computed table keys. Do not evaluate arbitrary
    // map code in place of the known helper.
    assert.equal(body, template.replaceAll("DataTableSetString(true,error,",
        "DataTableSetString(true,UMSX_TableKey(error),"));
}

const js = body.replace(/^bool (\w+)\(([^)]*)\)/, (_, name, args) =>
    "function " + name + "(" + args.replace(/\b(?:int|string) /g, "") + ")")
    .replace(/^(\s*)(?:int|string) /gm, "$1let ");
const run = new vm.Script(js + "\nUMSF52_ExistingOwner(key,id,owner,slot,kind,phase);");
const slot = "A_1", other = "A_2", kind = 3, maxPlayers = 17;
const cases = [
    { name: "current window", ok: true },
    { name: "new window in same slot", parent: 99, owner: 99, ok: true },
    { name: "hidden previous window", parent: 88, ok: true },
    { name: "closed slot with hidden child", parent: 88, owner: 0, ok: true },
    { name: "previous window visible to first player", parent: 88, visible: 1, ok: false },
    { name: "previous window visible to last player", parent: 88, visible: maxPlayers - 1, ok: false },
    { name: "hidden foreign window", parent: 88, tag: other, ok: false },
    { name: "same numeric ID registered elsewhere", tag: other, ok: false },
    { name: "wrong control type", type: kind + 1, ok: false },
    { name: "no parent", parent: 0, ok: false },
    { name: "retired window", retired: true, ok: false },
    { name: "empty slot", id: 0, ok: true },
    { name: "invalid slot", id: -1, ok: true },
    { name: "unregistered previous window hidden", parent: 88, tag: null, ok: true },
    { name: "unregistered previous window visible", parent: 88, tag: null, visible: 2, ok: false },
];

let checked = 0;
for (const { name, id = 12, owner = 44, parent = 44, tag = slot, type = kind,
    retired = false, visible = 0, ok } of cases) {
    for (const phase of [0, 1, 2]) {
        const description = name + " (phase " + phase + ")";
        const key = "K" + checked;
        const registry = new Map(), errors = [], seats = [];
        if (retired) registry.set("UMS.ui.retired." + parent, true);
        if (tag !== null) registry.set("UMS.existing.dialog." + parent, tag);
        const context = {
            key, id, owner, slot, kind, phase,
            c_maxPlayers: maxPlayers,
            IntToString: String,
            UMSX_TableKey: k => k,
            DialogControlGetDialog(control) {
                assert.ok(id > 0 && control === id, description);
                return parent;
            },
            DialogControlGetType(control) {
                assert.ok(id > 0 && control === id, description);
                return type;
            },
            DialogIsVisible(dialog, player) {
                assert.equal(dialog, parent, description);
                assert.ok(player >= 1 && player < maxPlayers, description);
                seats.push(player);
                return player === visible;
            },
            DataTableValueExists(global, k) {
                assert.equal(global, true, description);
                return registry.has(k);
            },
            DataTableGetString(global, k) {
                assert.equal(global, true, description);
                assert.ok(registry.has(k), description);
                return registry.get(k);
            },
            DataTableSetString(global, k, value) {
                assert.equal(global, true, description);
                assert.ok(value.endsWith(key), description);
                errors.push(k);
            }
        };
        assert.equal(run.runInNewContext(context, { timeout: 1000 }), ok, description);
        const channel = phase === 2 ? "UMS.VerifyError" : "UMS.Block";
        assert.deepEqual(errors, ok ? [] : [channel], description);
        const scanned = visible || (ok && parent !== owner ? maxPlayers - 1 : 0);
        assert.deepEqual(seats, Array.from({ length: scanned }, (_, i) => i + 1), description);
        checked++;
    }
}
assert.equal(checked, 45);
console.log("PASS", checked, "existing control owner checks across capture, preflight and verification");
