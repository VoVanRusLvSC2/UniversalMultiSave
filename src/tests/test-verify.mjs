import assert from "node:assert/strict";
import {compare, world, testOwner, testUnexpectedChild} from "../labs/world-sample.mjs";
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

assert.deepEqual(testOwner(1,3,0),[true,3]);
assert.deepEqual(testOwner(0,0,0),[true,0]);
assert.deepEqual(testOwner(0,0,2),[false,2]);
assert.deepEqual(testOwner(1,3,0,false),[false,0]);
assert.deepEqual(testOwner(1,0,0),[false,0]);
assert.deepEqual(testOwner(1,3,2),[false,2]);
console.log("PASS neutral recovery, original neutral, rejected ownership change and invalid routing");

assert.match(testUnexpectedChild(true),/Passengers expected 0 found 1/);
assert.match(testUnexpectedChild(false),/Items expected 0 found 1/);
console.log("PASS world readback fails on extra live inventory or cargo before a success report");
