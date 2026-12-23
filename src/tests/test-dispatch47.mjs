// Exercise generated Galaxy in both directions and with new session handles.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import vm from "node:vm";

const output=execFileSync("python",["-B","-c",[
    'from ums_scenario.fields import generate',
    'src="trigger gt_A; trigger gt_B; trigger[101][41] gv_handlers; void set(int i){gv_handlers[i][3]=gt_A; gv_handlers[2][4]=gt_B;}"',
    'for bad in ["Escape(gv_handlers);","gv_handlers[2][1]=Factory();","gv_handlers[2][1]=gt_B; } void other(trigger gt_A){"]: ',
    '    try:generate(src[:-1]+bad+"}",[],[],expanded=True)',
    '    except ValueError as e:assert "1024 trigger" in str(e)',
    '    else:raise AssertionError(bad)',
    'print(generate(src,[],[],expanded=True)[0])',
].join("\n")],{encoding:"utf8"});
const name=output.match(/bool (UMSD_\w+)\(int uxPhase/)[1];
for(const phase of [0,1,2]) assert(output.includes("if (!"+name+"("+phase+"))"));
const code=output.match(/^int UMSD_[^]*?^bool UMSD_[^]*?^}/m)[0]
    .replace(/^(?:int|trigger|bool) /gm,"function ")
    .replace(/\((?:int|trigger) /g,"(")
    .replace(/^    (?:int|string|trigger) /gm,"    let ")
    .replace(/uxPos\/(\d+)/g,"Math.floor(uxPos/$1)");
const bank=new Map();
const grid=Array.from({length:101},()=>Array(41).fill(null));
const ctx={gt_A:{},gt_B:{},gv_handlers:grid,IntToString:String,c_timeReal:1,Wait(){},
    UMS_SaveInt:(k,v)=>bank.set(k,v),UMS_LoadInt:k=>bank.get(k)??0};
vm.runInNewContext(code,ctx);
const io=ctx[name];
grid[0][0]=ctx.gt_A;
grid[100][40]=ctx.gt_B;
assert(io(0));
assert.equal(bank.size,Math.ceil(4141/30)+2);
ctx.gt_A={};ctx.gt_B={};
for(const row of grid) row.fill(ctx.gt_B);
assert(io(1));
assert(grid.flat().every(t=>t===ctx.gt_B));
assert(io(2));
assert.equal(grid[0][0],ctx.gt_A);
assert.equal(grid[100][40],ctx.gt_B);
assert.equal(grid.flat().filter(Boolean).length,2);
const last=[...bank.keys()].find(k=>k.endsWith("M138"));
const first=[...bank.keys()].find(k=>k.endsWith("T0"));
for(const [k,bad] of [[last,0],[last,3],[first,0],[first,3]]){
    const was=bank.get(k);bank.set(k,bad);assert(!io(1));bank.set(k,was);
}
grid[50][20]={};
assert(!io(0));
console.log("PASS AST dispatch table, 4141 slots, null reset, changed session, unknown targets and damaged masks");
