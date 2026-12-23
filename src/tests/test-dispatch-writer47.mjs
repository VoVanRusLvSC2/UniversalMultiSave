import vm from 'node:vm';
import assert from 'node:assert/strict';
import {execFileSync} from "node:child_process";

// Create synthetic source. No private map or game assets required.
const output=execFileSync("python",["-B","-c",[
    "from ums_scenario.compiler.dispatch import emit",
    "from ums_scenario.frontend.recovery_ast import index",
    "items = ['worker'+str(i) for i in range(144)]",
    "source = ''.join('trigger '+name+';' for name in items)",
    "source += 'trigger[41] registry; int n; void Add(trigger t){n+=1;registry[n]=t;}'",
    "source += 'void Populate(int which){'+''.join('if(which=='+str(i)+'){Add('+v+');}' for i,v in enumerate(items))+'}'",
    "keys = dict(index(source)['state']['dispatch'])['registry']",
    "print(emit(('registry',(41,),keys)))",
].join("\n")],{encoding:"utf8"});
const keys=[...output.matchAll(/if \(uxValue==(\w+)\)/g)].map(v=>v[1]);
assert.equal(keys.length,144);
const name=output.match(/bool (UMSD_\w+)\(int uxPhase/)[1];
const code=output.match(/^int UMSD_[^]*?^bool UMSD_[^]*?^}/m)[0]
    .replace(/^(?:int|trigger|bool) /gm,"function ")
    .replace(/\((?:int|trigger) /g,"(")
    .replace(/^    (?:int|string|trigger) /gm,"    let ")
    .replace(/uxPos\/(\d+)/g,"Math.floor(uxPos/$1)");

const bank=new Map(),table=Array(41).fill(null);
const ctx={registry:table,IntToString:String,c_timeReal:1,Wait(){},
UMS_SaveInt:(k,v)=>bank.set(k,v),UMS_LoadInt:k=>bank.get(k)??0};
vm.runInNewContext(code,ctx);
const seen=new Set();
for(let i=0;i<100;i++){
 const shape=table.map((v,j)=>j===(i%41)?null:keys[(i*41+j)%144]);
 for(const key of keys)ctx[key]={};
 shape.forEach((v,j)=>{table[j]=v?ctx[v]:null;if(v)seen.add(v)});
 assert(ctx[name](0));
 for(const key of keys)ctx[key]={};
 table.fill(ctx[keys[0]]);
 assert(ctx[name](1));assert(ctx[name](2));
 shape.forEach((v,j)=>assert.equal(table[j],v?ctx[v]:null));
}
assert.equal(seen.size,144);console.log("PASS typed writer table 41 slots, 144 targets, null and remapped identity x100");
