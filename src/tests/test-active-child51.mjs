// Execute the Galaxy ownership checks. Property codecs are tested separately
// in test-ordered-window50. The optional argument exercises packed aliases too.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const helper = readFileSync(new URL("../ums_scenario/galaxy/ActiveChild51.galaxy",
    import.meta.url), "utf8").replaceAll("\r", "").trim();
const bank = new Map(), controls = new Map(), errors = new Map();
const calls = [];
const api = {
    c_invalidDialogId: -1,
    c_invalidDialogControlId: -1,
    c_triggerControlTypeEditBox: 5,
    UMS_SaveInt: (key, value) => bank.set(key, value),
    UMS_LoadInt: key => bank.get(key) ?? 0,
    DataTableSetString: (_, key, value) => errors.set(key, value),
    UMSX_StandardControl: id => controls.get(id).standard,
    DialogControlGetType: id => controls.get(id).type,
    DialogControlGetDialog: id => controls.get(id).owner,
    UMSF49_SharedEdit(key, id, before) {
        assert.equal(controls.get(id).type, editBox);
        calls.push([key, before]);
        return controls.get(id).valid;
    },
    UMSF49_SeatRecord(key, id, parent, kind, before, record) {
        assert.equal(controls.get(id).owner, parent);
        assert.equal(record, kind + 2);
        calls.push([key, before]);
        return controls.get(id).valid;
    }
};
const editBox = api.c_triggerControlTypeEditBox;
function execute(body) {
    const js = body.replace(/^(?:bool|int) (\w+)\(([^)]*)\)/gm,
        (_, name, args) => "function " + name + "(" + args.replace(/\w+ (\w+)/g, "$1") + ")")
        .replace(/^    (int|string) /gm, "    let ");
    vm.runInNewContext(js, api, {timeout: 1000});
}
execute(helper);
for (const shape of [false, true]) {
    for (const cell of [false, true]) {
        let checked = 0;
        api.UMSF49_VerifyWindow = (key, id) => key === "W" && id === 2 && shape;
        api.UMSF49_FixedCell = (key, id, occupied, before) => {
            checked++;
            assert.deepEqual([key, id, occupied, before], ["W", 2, true, false]);
            return cell;
        };
        assert.equal(api.UMSF51_CheckActiveWindow("W", 2), shape && cell);
        assert.equal(checked, Number(shape));
    }
}
const slots = [1, editBox, -1, 3];
for (let cycle = 0; cycle <= 100; cycle++) {
    controls.clear();
    const owner = 100 + cycle;
    slots.forEach((type, i) => {
        const key = "Control" + i;
        const id = type < 0 ? -1 : 1000 + cycle * 10 + i;
        const live = {owner, type, standard: true, valid: true};
        if (type >= 0) controls.set(id, live);
        const run = phase => api.UMSF51_ActiveChild(key, id, owner, type, phase);
        if (!cycle) {
            assert(run(0));
            assert.equal(bank.get(key + "Raw48"), type + 2);
            return;
        }
        for (const phase of [1, 2]) {
            calls.length = 0;
            assert(run(phase));
            assert.deepEqual(calls, type < 0 ? [] : [[key, phase === 1]]);
            const tag = phase === 1 ? "UMS.Block" : "UMS.VerifyError";
            const reject = fn => {
                errors.clear();
                assert.equal(fn(), false);
                assert(errors.get(tag)?.includes(key));
            };
            const original = bank.get(key + "Raw48");
            bank.delete(key + "Raw48");
            reject(() => run(phase));
            bank.set(key + "Raw48", original);
            if (type < 0) {
                bank.set(key + "Seats48", 1);
                reject(() => run(phase));
                bank.delete(key + "Seats48");
                reject(() => api.UMSF51_ActiveChild(key, 17, owner, type, phase));
            } else {
                for (const [prop, invalid] of [["owner", owner + 1], ["type", type + 1], ["standard", false]]) {
                    const value = live[prop];
                    live[prop] = invalid;
                    reject(() => run(phase));
                    live[prop] = value;
                }
                live.valid = false;
                assert.equal(run(phase), false);
                live.valid = true;
            }
            assert(run(phase));
        }
    });
}
console.log("PASS active children x100, fresh IDs, vacant cells, stale parents, type and record checks");

if (process.argv[2]) {
    const script = readFileSync(process.argv[2], "utf8").replaceAll("\r", "");
    const linked = helper.replaceAll("DataTableSetString(true,error,",
        "DataTableSetString(true,UMSX_TableKey(error),");
    assert.equal(script.split(linked).length, 2);
    const leads = [...script.matchAll(/^int (UMSF51_Lead\w+)\(\) \{\n    int seat=0;[\s\S]*?^\}\nint \1Owner\(\) \{[\s\S]*?^\}/gm)];
    assert(leads.length > 0);
    for (const [body, name] of leads) {
        const size = Number(body.match(/while \(seat<(\d+)\)/)[1]);
        const [window, button] = [...new Set([...body.matchAll(/(\w+)\[seat\]/g)].map(m => m[1]))];
        const host = api[window] = Array(size).fill(-1);
        const close = api[button] = Array(size).fill(-1);
        execute(body);
        const check = (seat, id) => {
            assert.equal(api[name](), seat);
            assert.equal(api[name + "Owner"](), id);
        };
        check(-1, 0);
        host[size - 1] = 45;
        check(-1, 0);
        close[size - 1] = 46;
        check(size - 1, 45);
        host[0] = 45;
        close[0] = 46;
        check(0, 45);
        host[0] = 55;
        check(-1, 0);
        host[0] = 45;
        close[0] = 47;
        check(-1, 0);
        host[0] = -1;
        check(-1, 0);
        close[0] = -1;
        check(size - 1, 45);
    }
    console.log("PASS packed owner and alias checks for", leads.length, "active groups");
}
