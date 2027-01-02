import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const body=fs.readFileSync("mod/Report.galaxy","utf8")
    .match(/^bool ums_verifyIdentity\([^]*?^\}/m)[0]
    .replace(/^bool ums_verifyIdentity.+$/m,"function verify(i,s,u,seen) {")
    .replace(/^(\s*)(int|string|unit) /gm,"$1let ");
const host={valid:true,inventory:new Set()};
const ctx={ums_error:"",ums_num:String,ums_ref:n=>n===1?host:null,
    StringWord:(s,n)=>s[n],ums_i:(s,n)=>Number(s[n]??0),
    UnitGroupHasUnit:(g,u)=>g.has(u),UnitGroupAdd:(g,u)=>g.add(u),
    UnitIsValid:u=>u.valid,UnitIsAlive:u=>u.alive,UnitGetType:u=>u.type,
    UnitTransport:u=>u.transport,UnitInventoryGroup:u=>u.inventory,
    UnitInventorySlot:u=>u.slot,UnitInventoryContainer:u=>u.container};
vm.runInNewContext(body,ctx);
const passenger={type:"A",valid:true,alive:true,transport:host};
const cargo={1:"A",6:1};
const seen=new Set();
assert(ctx.verify(2,cargo,passenger,seen));
assert(!ctx.verify(3,cargo,passenger,seen));
assert.match(ctx.ums_error,/duplicate/);
for (const u of [null,{...passenger,valid:false},{...passenger,alive:false},
                 {...passenger,type:"B"},{...passenger,transport:null}]){
    assert(!ctx.verify(2,cargo,u,new Set()));
}
const item={type:"C",valid:true,alive:true,container:0,slot:2};
const record={1:"C",7:1,17:0,18:2};
assert(!ctx.verify(4,record,item,new Set()));
host.inventory.add(item);
assert(ctx.verify(4,record,item,new Set()));
item.slot=0;
assert(!ctx.verify(4,record,item,new Set()));
for(let i=0;i<9000;i++) assert(ctx.verify(i+10,cargo,{...passenger},seen));
assert.equal(seen.size,9001);
console.log("PASS unit identity readback detects missing, duplicate, wrong passenger and inventory bindings");

ctx.ums_expected=[0,0,1,1];
ctx.ums_actual=[0,0,1,1];
ctx.c_unitCountAll=0;
ctx.UnitGroupCount=g=>g.length;
ctx.UnitGroupUnit=(g,i)=>g[i-1];
for(const name of ["ums_liveContents","ums_verifyContents"]){
    const src=fs.readFileSync("mod/Report.galaxy","utf8")
        .match(new RegExp("^(int|bool) "+name+"\\([^]*?^\\}","m"))[0]
        .replace(/^(int|bool) /,"function ").replace(/\b(unitgroup|int) (?=\w+[,)]|\w+, )/g,"")
        .replace(/^(\s*)(int|unit) /gm,"$1let ");
    vm.runInNewContext(src,ctx);
}
assert.equal(ctx.ums_liveContents(null),0);
assert.equal(ctx.ums_liveContents([passenger,null,{valid:false},{valid:true,alive:false}]),1);
assert(ctx.ums_verifyContents(1,1));
assert(!ctx.ums_verifyContents(1,2));
assert(!ctx.ums_verifyContents(2,1));
ctx.ums_actual[2]=0;
assert(!ctx.ums_verifyContents(1,1));
console.log("PASS reject extra future passengers, inventory and missing reverse cargo membership");

// SC2 can return a live cargo group before restoring the transport state bit.
// The count is only a reason to inspect the group, never the number to credit.
const scan = fs.readFileSync("mod/Report.galaxy","utf8")
    .match(/if \(UnitTestState\(u,c_unitStateIsTransport\)[^{]+\{\s*passengers\+=ums_liveContents\(UnitCargoGroup\(u\)\);\s*\}/)[0];
Object.assign(ctx, {
    c_unitStateIsTransport: 1, c_unitCargoUnitCount: 2,
    UnitTestState: u => u.flag, UnitCargoValue: u => u.count,
    UnitCargoGroup: u => u.contents,
});
const tally = vm.runInNewContext("(u)=>{let passengers=0;" + scan + "return passengers;}",ctx);
ctx.ums_actual[2]=1;
const bunker={flag:false,count:1,contents:[passenger]};
assert(ctx.ums_verifyContents(tally(bunker),1));
assert(!ctx.ums_verifyContents(tally({...bunker,contents:[]}),1));
assert(!ctx.ums_verifyContents(tally({...bunker,contents:[passenger,{...passenger}]}),1));
assert.equal(tally({...bunker,flag:true,count:0}),1);
assert.equal(tally({...bunker,count:0,contents:null}),0);
console.log("PASS live cargo without the transport bit, missing members and surplus checks");
