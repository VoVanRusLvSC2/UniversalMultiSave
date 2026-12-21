import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";

const script = execFileSync("python", ["-c", String.raw`from ums_scenario.fields import generate
print(generate("text[1001][13] gv_a;\nint[512] gv_b;\n", [], [], expanded=True)[0])
`], {encoding:"utf8"});
const gv_a = Array.from({length:1001},()=>Array(13).fill(null));
const gv_b = Array(512).fill(0);
const data = new Map();
const put = (k,v) => data.set(k,v);
const get = k => { assert(data.has(k)); return data.get(k); };
const api = {gv_a,gv_b, UMS_SaveText:put,UMS_SaveInt:put,UMS_SaveString:put,
    UMS_LoadText:get,UMS_LoadInt:get,UMS_LoadString:get,IntToString: n=>String(Math.floor(n)),
    Wait(){}, c_timeReal:1};
function run(action) {
    const body = script.split("void UMS_Auto"+action+"() {")[1].split(/\r?\n}/)[0]
        .replace(/\b(int|string) /g,"let ");
    Function(...Object.keys(api),body)(...Object.values(api));
}
for(const i of [0,29,30,4095,4096,13012])gv_a[Math.floor(i/13)][i%13]="Текст "+i;
gv_b[511]=-17;
const expected=structuredClone([gv_a,gv_b]);
run("Save");
assert(data.size<500);
for(const row of gv_a)row.fill("future");
gv_b.fill(42);
run("Restore");
assert.deepEqual([gv_a,gv_b],expected);
console.log("PASS sparse arrays, group boundaries, partial tail and removal of later edits");
