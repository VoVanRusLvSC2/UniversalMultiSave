import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";

const script = execFileSync("python", ["-c", String.raw`from ums_scenario.fields import generate
print(generate("text[1001][13] gv_a;\nint[512] gv_b;\nunitgroup[1001][13] gv_c;\npoint[512] gv_d;\n", [], [], expanded=True)[0])
`], {encoding:"utf8"});
const gv_a = Array.from({length:1001},()=>Array(13).fill(null));
const gv_b = Array(512).fill(0);
const gv_c = Array.from({length:1001},()=>Array.from({length:13},()=>[]));
gv_c[0][0]=null;
gv_c[999][1]=[4,8];
const gv_d=Array(512).fill(null);
gv_d[511]=[2,3];
const data = new Map();
const put = (k,v) => data.set(k,v);
const get = k => { assert(data.has(k)); return data.get(k); };
let yields=0;
const api = {gv_a,gv_b,gv_c,gv_d,
    UnitGroupEmpty:()=>[],UnitGroupCount:g=>g.length,c_unitCountAll:0,
    UMS_SaveGroup:(k,g)=>put('G'+k,g.slice()),UMS_LoadGroup:k=>get('G'+k),
    UMS_SavePoint:(k,v)=>put('P'+k,v),UMS_LoadPoint:k=>get('P'+k),
    UMS_SaveBool:(k,v)=>put('B'+k,v),UMS_LoadBool:k=>get('B'+k), UMS_SaveText:put,UMS_SaveInt:put,UMS_SaveString:put,
    UMS_LoadText:get,UMS_LoadInt:k=>data.get(k)??0,UMS_LoadString:get,IntToString: n=>String(Math.floor(n)),
    Wait(){yields++}, c_timeReal:1};
function run(action) {
    const body = script.split("void UMS_Auto"+action+"() {")[1].split(/\r?\n}/)[0]
        .replace(/\b(int|string) /g,"let ");
    Function(...Object.keys(api),body)(...Object.values(api));
}
for(const i of [0,29,30,4095,4096,13012])gv_a[Math.floor(i/13)][i%13]="Текст "+i;
gv_b[511]=-17;
const expected=structuredClone([gv_a,gv_b,gv_c,gv_d]);
run("Save");
assert(data.size<27);
assert.equal(yields,1);
for(const row of gv_a)row.fill("future");
gv_b.fill(42);
for (const row of gv_c) row.fill([100]);
gv_d.fill([5,6]);
run("Restore");
assert.deepEqual([gv_a,gv_b,gv_c,gv_d],expected);
assert.equal(yields,2);
for(const row of gv_a)row.fill("dense");
yields=0;
run("Save");
assert(yields>=25);
console.log("PASS sparse arrays, group boundaries, partial tail and removal of later edits");
