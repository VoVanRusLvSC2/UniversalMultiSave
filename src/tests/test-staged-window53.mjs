// Check the emitted validation logic against independent engine and bank views.
// A stopped worker may leave one child with no remaining frame.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const read = file => readFileSync(file, "utf8").replaceAll("\r", "");
let source = read(new URL("../ums_scenario/galaxy/StagedWindow53.galaxy", import.meta.url)).trim();
const scheduler = read(new URL("../../rust/galaxy/src/frames.rs", import.meta.url));
const capacity = process.argv[2] ? Number(scheduler.match(/pub const CAPACITY: u32 = (\d+);/)[1]) : 4;
source = source.replace("@capacity", String(capacity));
if (process.argv[2]) {
    const script = read(process.argv[2]);
    const linked = source.replaceAll("DataTableSetString(true,error,", "DataTableSetString(true,UMSX_TableKey(error),");
    const matches = [source, linked].filter(body => script.includes(body));
    assert.equal(matches.length, 1);
    source = matches[0];
    assert.equal(script.split(source).length, 2);
}

const bank = new Map(), owners = new Map();
let failure;
const api = {
    c_invalidDialogId: -1,
    c_invalidDialogControlId: -1,
    DialogControlGetDialog(id) {
        assert(owners.has(id), "unexpected read from a missing child");
        return owners.get(id);
    },
    UMSX_TableKey: key => key,
    DataTableSetString: (_, key) => { failure = key; },
    libA55E0401_gf_GuiGet: key => bank.get(key) ?? "",
    UMS_LoadInt: key => bank.get(key) ?? 0,
    UMS_LoadBool: key => bank.get(key) ?? false,
    IntToString: String,
};
vm.runInNewContext(source.replace(/^bool (\w+)\(([^)]*)\)/m,
    (_, name, args) => "function " + name + "(" + args.replace(/\w+ (\w+)/g, "$1") + ")")
    .replace(/^    (int|string|bool) /gm, "    let "), api);
const owner = 67, steps = 2;
function validate(phase, live, expected) {
    failure = undefined;
    const valid = api.UMSF53_StagedWindow("W", "A", "B", ...live, owner, steps, phase);
    assert.equal(valid, expected);
    assert.equal(failure, expected ? undefined : phase === 2 ? "UMS.VerifyError" : "UMS.Block");
}
for (let run = 1; run <= 100; run++) {
    const id = run * 10;
    owners.clear();
    owners.set(id + 1, id);
    owners.set(id + 2, id);
    owners.set(id + 3, id + 5);
    const states = [[-1, -1, -1], [id, id + 1, -1], [id, id + 1, id + 2]];
    for (const live of states) validate(0, live, true);
    for (const bad of [[id, id + 1, id + 1], [id, -1, id + 2], [id, id + 3, -1]]) {
        validate(0, bad, false);
        validate(1, bad, false);
    }
    for (const [index, saved] of states.entries()) {
        bank.clear();
        bank.set("IWLife", index ? "2" : "1");
        bank.set("IAChild", bank.get("IWLife"));
        bank.set("IBChild", index === 2 ? "2" : "1");
        bank.set("WLive", index !== 0);
        for (const live of states) {
            validate(1, live, true);
            validate(2, live, live === saved);
        }
        bank.set("UW18Count", capacity);
        bank.set("UW18_" + capacity + "_owner", owner);
        for (const step of [0, 1, 2, 3]) {
            bank.set("UW18_" + capacity + "_step", step);
            validate(1, states[2], index === 1 && step >= 1 && step <= steps);
        }
        bank.set("UW18_" + capacity + "_step", steps);
        bank.set("UW18_1_owner", owner);
        bank.set("UW18_1_step", 1);
        validate(1, saved, false);
        for (const count of [-1, capacity + 1]) {
            bank.set("UW18Count", count);
            validate(1, saved, false);
        }
        bank.set("UW18Count", 0);
        for (const key of ["IWLife", "IAChild", "IBChild"]) {
            const original = bank.get(key);
            bank.delete(key);
            validate(1, saved, false);
            validate(2, saved, false);
            bank.set(key, original);
        }
    }
}
console.log("PASS staged window x100, child ownership, absence, wait boundaries and damaged histories");
