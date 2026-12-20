import assert from "node:assert/strict";
import {compare, world} from "./labs/world-sample.mjs";
const [expected,actual,first]=compare();
assert.equal(actual,expected);
assert.equal(first,"");
for (const [field,kind] of [["life","Unit"],["minerals","Resource"],["upgrade","Upgrade"]]){
    world[field]++;
    const [before,after,error]=compare();
    assert.equal(before,expected);
    assert.notEqual(after,expected);
    assert(error.startsWith(kind));
    world[field]--;
    assert.equal(compare()[1],expected);
}
console.log("PASS world sample, mapped owner and first mismatch for unit, currency and upgrade");
