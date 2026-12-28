// Run emitted Galaxy against engine doubles with fresh handle identities.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import vm from "node:vm";

const src=execFileSync("python",["-c",[
    "from ums_scenario.analysis.vision_registry import observe_map",
    "from ums_scenario.templates import Lifecycle",
    "from ums_scenario.analysis.globals import ScriptState",
    "code='revealer[2][4] gv_view;\\nbool gt_Give_Func(bool testConds,bool runActions){VisRevealerCreate(1,RegionFromId(7));DataTableSetRevealer(true,key,VisRevealerLastCreated());return true;}'",
    "plain=code[code.index('bool gt_'):]",
    "for helper,ok in [('UMSR47_Drop_items',True),('UMSR47_Find',False)]:",
    "    worker='void '+helper+'(int i){}'",
    "    mapped,support,_=observe_map({},worker,plain,ScriptState(),(),Lifecycle())",
    "    assert ('UMSR47_DataTableSetRevealer' in mapped)==ok",
    "    assert ('UMSR47_SaveTableSight' in support)==ok",
    "code,workers,owners=observe_map({},'',code,ScriptState(),(7,),Lifecycle())",
    "assert 'UMSR47_VisRevealerCreate' in code and 'gv_view[][]' in owners",
    "assert 'UMSR47_DataTableSetRevealer' in code and 'UMSR47_LoadTableSight' in workers",
    "print(workers)",
    "from ums_scenario.templates import galaxy",
    "print(galaxy('VisionPlayable'))"
].join("\n")],{encoding:"utf8"}).replaceAll("\r","");
const table=new Map(),bag=new Map(),placed={id:7},live=new Set();
const ctx={
    c_dataTypeRevealer:28,
    libA55E0401_gf_GuiGet(k){
        const value=bag.get((k[0]==="B"?"Bool":"Int")+k.slice(1));
        return value==null?"":typeof value==="boolean"?String(+value):String(value);
    },
    DataTableSetRevealer:(shared,k,h)=>{if(shared)table.set(k,h)},
    DataTableGetRevealer:(_,k)=>table.get(k),
    DataTableValueExists:(_,k)=>table.has(k),
    DataTableValueType:(_,k)=>typeof table.get(k)==="number"?1:28,
    DataTableValueRemove:(_,k)=>table.delete(k),
    gv_view:[Array(4).fill(null),Array(4).fill(null)],
    IntToString:String,RegionFromId:i=>i===7?placed:null,RegionEntireMap:()=>({world:true}),
    Point:(x,y)=>({x,y}),PointGetX:p=>p.x,PointGetY:p=>p.y,
    RegionRect:(x,y,a,b)=>({lo:{x,y},hi:{x:a,y:b}}),
    RegionCircle:({x,y},r)=>({lo:{x:x-r,y:y-r},hi:{x:x+r,y:y+r},r}),
    RegionGetBoundsMin:a=>a.lo,RegionGetBoundsMax:a=>a.hi,
    UMS_GetMappedPlayer:i=>i===1?2:i,
    DataTableSetString(_,k,v){ctx[k]=v;},
    VisRevealerLastCreated:()=>ctx.last??null,
    VisRevealerCreate(player,area){const h={player,area,on:true};live.add(h);ctx.last=h;return h;},
    VisRevealerEnable(h,on){assert(live.has(h));h.on=on;},
    VisRevealerDestroy(h){assert(live.delete(h));}
};
for(const [type,def] of [["Int",0],["Bool",false],["Point",null],["String",""]]) {
    ctx["UMS_Save"+type]=(key,v)=>bag.set(type+key,v);
    ctx["UMS_Load"+type]=key=>type==="Int" ? Number(bag.get(type+key)??def) : (bag.get(type+key)??def);
}
for(const [,size,name] of src.matchAll(/^\w+\[(\d+)\] (\w+);/gm)) ctx[name]=Array(+size).fill(null);
for(const [,name] of src.matchAll(/^revealer (umsr47\w+);/gm)) ctx[name]=null;
for(const [,name] of src.matchAll(/^(?:int|bool) (umsr47\w+);/gm)) ctx[name]=0;
for(const [code] of src.matchAll(/^\w+ UMSR47_\w+\([^\n]*\) \{[^]*?^\}/gm)){
    vm.runInNewContext(code.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,p)=>"function "+n+"("+p.replace(/\w+ (\w+)/g,"$1")+")")
        .replace(/^(\s*)(int|region|point|bool|revealer|string) (\w+)/gm,"$1let $3"),ctx);
}
const create=ctx.UMSR47_VisRevealerCreate;
const a=create(1,placed);
ctx.gv_view[0][1]=a;
ctx.gv_view[1][3]=a;
ctx.UMSR47_VisRevealerEnable(a,false);
ctx.gv_view[0][2]=create(3,ctx.UMSR47_RegionCircle({x:6,y:9},4));
create(4,ctx.UMSR47_RegionRect(1,2,7,9));
ctx.UMSR47_DataTableSetRevealer(true,"Alias",a);
ctx.UMSR47_DataTableSetRevealer(true,"Alias",a);
ctx.UMSR47_DataTableSetRevealer(true,"Other",a);
ctx.UMSR47_DataTableSetRevealer(false,"Local",a);
ctx.UMSR47_SaveVision();
ctx.UMSR47_SaveTableSight();
assert.equal(bag.get("IntSightTable"),3);
assert(!ctx["UMS.Block"]);
assert(ctx.UMSR47_ValidateVision());
for(let i=0;i<100;i++){
    ctx.UMSR47_VisRevealerDestroy(ctx.gv_view[0][1]);
    const future=create(5,ctx.UMSR47_RegionEntireMap());
    ctx.gv_view[1][0]=future;
    ctx.UMSR47_DataTableSetRevealer(true,"Future",future);
    ctx.UMSR47_DataTableSetRevealer(true,"Reused",future);
    table.set("Reused",5);
    ctx.UMSR47_LoadVision();
    assert(!ctx["UMS.Block"]);
    assert.equal(live.size,3);
    assert.equal(ctx.UMSR47_VisRevealerLastCreated().player,4);
    assert(!live.has(future));
    assert.equal(ctx.gv_view[1][0],null);
    const restored=ctx.gv_view[0][1];
    ctx.UMSR47_LoadTableSight();
    assert.equal(table.get("Alias"),restored);
    assert.equal(table.get("Other"),restored);
    assert(!table.has("Future"));
    assert.equal(table.get("Reused"),5);
    assert(!ctx["UMS.VerifyError"]);
    assert.equal(restored,ctx.gv_view[1][3]);
    assert.deepEqual(restored,{player:2,area:placed,on:false});
    assert.equal(ctx.gv_view[0][2].area.r,4);
    assert.deepEqual([...live].find(h=>h.player===4).area,ctx.RegionRect(1,2,7,9));
}
const before=[...live], alias=table.get("Alias");
// Missing and zero have different meanings in a sparse grid. Each invalid
// record must leave both the engine objects and table aliases untouched.
for(const [key,value] of [["IntSightCursor50",null],["IntSightCursor50",5],["IntSightCursor50","04"],["IntSightRef0_",null],["IntSightRef0_0i0",null],
                         ["IntSightRef0_0i0","00"],["IntSightRef0_1i1",1],["IntSight47_1P",0],["IntSight47_1",9001],
                         ["IntSightRef0_1",0],["PointSight47_2H",null],
                         ["BoolSight47_1",null],["BoolSight47_3","invalid"],["IntSight47_3",0],
                         ["PointSight47_2H",{x:10,y:14}],["PointSight47_3L",{x:9,y:2}]]) {
    const saved=bag.get(key);
    ctx["UMS.Block"]="";
    bag.set(key,value);
    assert.equal(ctx.UMSR47_ValidateVision(),false,key);
    assert(before.every(h=>live.has(h)));
    ctx.UMSR47_LoadVision();
    assert.ok(ctx["UMS.Block"],key);
    assert.equal(live.size,before.length);
    assert.ok(before.every(h=>live.has(h)));
    assert.equal(table.get("Alias"),alias);
    assert.equal(ctx.gv_view[0][1],alias);
    bag.set(key,saved);
}
console.log("PASS invalid vision reference, duplicate index, owner and shape preserve existing emitters");
const originalCreate=ctx.VisRevealerCreate;
for(let trial=0;trial<100;trial++){
    const previousCursor=ctx.UMSR47_VisRevealerLastCreated();
    let allocations=0;
    ctx["UMS.Block"]="";
    ctx.VisRevealerCreate=(player,area)=>++allocations===2 ? null : originalCreate(player,area);
    ctx.UMSR47_LoadVision();
    assert.match(ctx["UMS.Block"],/Cannot restore Sight47_3/);
    assert.equal(allocations,2);
    assert.equal(ctx.UMSR47_VisRevealerLastCreated(),previousCursor);
    assert.equal(live.size,before.length);
    assert(before.every(h=>live.has(h)));
    assert.equal(table.get("Alias"),alias);
    assert.equal(ctx.gv_view[0][1],alias);
    assert.equal(ctx.gv_view[1][3],alias);
    assert.equal(alias.on,false);
    assert(ctx.umsr47Pending.every(h=>h===null));
    assert(ctx.umsr47PendingArea.every(a=>a===null));
}
ctx.VisRevealerCreate=originalCreate;
console.log("PASS failed replacement x100 preserves the original roster, aliases and visibility");

bag.set("IntSightRef0_0i1",4);
ctx.UMSR47_LoadVision();
assert.match(ctx["UMS.Block"],/Invalid vision index/);
console.log("PASS vision x100 with remap, future deletion, slot reuse, disabled aliases, dynamic regions and corrupt index");

bag.set("IntSightRef0_0i1",1);
bag.set("IntSightTable0",5000);
ctx.UMSR47_LoadVision();
assert.ok(before.every(h=>live.has(h)));
assert.equal(table.get("Alias"),alias);
ctx.UMSR47_LoadTableSight();
assert.match(ctx["UMS.VerifyError"],/Missing vision table slot/);
console.log("PASS vision aliases x100, shared key removal, type reuse and invalid slot rejection");

bag.set("IntSightTable0",1+ctx.UMSR47_Find(alias));
ctx["UMS.Block"]="";
ctx["UMS.VerifyError"]="";
ctx.UMSR47_LoadVision();
ctx.UMSR47_LoadTableSight();
assert(!ctx["UMS.Block"] && !ctx["UMS.VerifyError"]);
assert.equal(live.size,3);
assert.equal(ctx.gv_view[0][1],alias);
assert.equal(table.get("Alias"),alias);
ctx.UMSR47_VisRevealerEnable(alias,true);
assert(alias.on);
console.log("PASS retry after aborted load preserves stable placed-source identity and accepts later changes");

// Reuse slot 1 after the higher-numbered dynamic sources were created.
// The physical last allocation at reload is a different object.
ctx.UMSR47_VisRevealerDestroy(alias);
const newest=create(5,placed);
assert.equal(ctx.UMSR47_Find(newest),1);
ctx.gv_view[0][1]=newest;
ctx.gv_view[1][3]=newest;
bag.clear();
ctx.UMSR47_SaveVision();
ctx.UMSR47_SaveTableSight();
assert.equal(bag.get("IntSightCursor50"),2);
for(let cycle=0;cycle<100;cycle++){
    ctx.UMSR47_LoadVision();
    ctx.UMSR47_LoadTableSight();
    const cursor=ctx.UMSR47_VisRevealerLastCreated();
    assert.equal(cursor,ctx.gv_view[0][1]);
    assert.notEqual(ctx.last,cursor);
    ctx.UMSR47_VisRevealerDestroy(cursor);
    assert(!live.has(cursor));
    assert.equal(ctx.UMSR47_VisRevealerLastCreated(),null);
    assert(live.has(ctx.last));
}
ctx.UMSR47_LoadVision();
const fromLibrary=ctx.VisRevealerCreate(3,placed);
assert.equal(ctx.UMSR47_VisRevealerLastCreated(),fromLibrary);
ctx.VisRevealerDestroy(fromLibrary);
const next=create(2,placed);
assert.equal(ctx.UMSR47_VisRevealerLastCreated(),next);
console.log("PASS restored script cursor x100, post-load destruction and later library or map creation");

// Slot zero means no live last source. It must not alias slot 1 when
// the previous cursor was destroyed, even if other sources are present.
ctx.UMSR47_VisRevealerDestroy(next);
bag.clear();
ctx.UMSR47_SaveVision();
ctx.UMSR47_SaveTableSight();
assert.equal(bag.get("IntSightCursor50"),1);
const future=create(1,placed);
ctx.UMSR47_LoadVision();
assert(!live.has(future));
assert.equal(ctx.UMSR47_VisRevealerLastCreated(),null);
assert(live.size>0);
console.log("PASS empty cursor stays empty after future creation and reload");

// Anonymous playable areas must use the saved bounds after a map expansion.
const playable=ctx.RegionRect(8,4,50,35);
ctx.UMSR47_CreatePlayableVision(2,playable);
bag.clear();
ctx.UMSR47_SaveVision();
ctx.UMSR47_SaveTableSight();
playable.hi={x:150,y:125};
for(let cycle=0;cycle<100;cycle++){
    ctx.UMSR47_LoadVision();
    ctx.UMSR47_LoadTableSight();
    const restored=ctx.UMSR47_VisRevealerLastCreated();
    assert.deepEqual(restored.area,ctx.RegionRect(8,4,50,35));
    assert.equal(restored.player,2);
    assert.equal(live.size,4);
    ctx.UMSR47_VisRevealerDestroy(restored);
    assert.equal(live.size,3);
}
console.log("PASS anonymous playable area x100 after expansion and repeated destruction");

// Preserve handle identity even when a constructor has aged out of the
// short recipe cache. Identical bounds must never merge distinct areas.
for(const shape of [()=>ctx.UMSR47_RegionRect(2,3,10,11),
                    ()=>ctx.UMSR47_RegionCircle({x:6,y:7},4)]){
    for(const h of [...live])ctx.UMSR47_VisRevealerDestroy(h);
    table.clear();
    ctx.gv_view.forEach(row=>row.fill(null));
    const area=shape(), other=shape();
    const first=create(3,area);
    for(let n=0;n<300;n++)ctx.UMSR47_RegionRect(n,0,n+1,1);
    const second=create(4,area), third=create(5,area);
    const distinct=create(6,other);
    // 'other' was never retained by a live source before eviction.
    ctx.UMSR47_VisRevealerDestroy(distinct);
    const independent=create(6,shape());
    ctx.UMSR47_VisRevealerDestroy(first);
    const head=create(7,area);
    ctx.UMSR47_VisRevealerDestroy(second);
    const middle=create(8,area);
    ctx.gv_view[0]=[head,middle,third,independent];
    ctx.UMSR47_VisRevealerEnable(middle,false);
    bag.clear();
    ctx.UMSR47_SaveVision();
    ctx.UMSR47_SaveTableSight();
    assert.equal(bag.get("IntSightLinks50"),3);
    assert.equal(bag.get("IntSight47_2A"),1);
    assert.equal(bag.get("IntSight47_3A"),2);
    assert(!bag.has("IntSight47_4A"));
    for(const [key,value] of [["IntSight47_2A",2],["IntSight47_2A",3],["IntSight47_2A","01"],
            ["IntSight47_3A",1],["IntSight47_2A",null],["IntSightLinks50",null],
            ["IntSightLinks50",4],["PointSight47_2L",{x:1,y:2}]]){
        const old=bag.get(key);
        bag.set(key,value);
        ctx.UMSR47_LoadVision();
        assert.match(ctx["UMS.Block"],/vision|Vision/);
        assert.deepEqual([...live],[third,independent,head,middle]);
        ctx["UMS.Block"]="";
        bag.set(key,old);
    }
    for(let n=0;n<100;n++){
        ctx.UMSR47_LoadVision();
        ctx.UMSR47_LoadTableSight();
        assert(!ctx["UMS.Block"] && !ctx["UMS.VerifyError"]);
        const [a,b,c,d]=ctx.gv_view[0];
        assert.equal(a.area,b.area);
        assert.equal(c.area,b.area);
        assert.notEqual(a.area,d.area);
        assert.deepEqual(a.area,d.area);
        assert(!b.on && a.on && c.on);
        assert.equal(live.size,4);
        const extra=create(9,c.area);
        assert.equal(ctx.umsr47Previous[ctx.UMSR47_Find(extra)],3);
        ctx.UMSR47_VisRevealerDestroy(extra);
        ctx.UMSR47_VisRevealerDestroy(b);
        assert.equal(ctx.umsr47Previous[3],1);
    }
    bag.delete("IntSightLinks50");
    bag.delete("IntSight47_2A");
    bag.delete("IntSight47_3A");
    ctx.UMSR47_LoadVision();
    assert(!ctx["UMS.Block"]);
    assert.equal(live.size,4);
    assert.notEqual(ctx.gv_view[0][0].area,ctx.gv_view[0][1].area);
}
console.log("PASS dynamic vision identity x100 per shape, cache eviction, link corruption and legacy banks");

// A placed ID alone cannot certify reuse if the engine handle was replaced.
const replacement={id:7};
const oldPlaced=create(3,placed);
const slot=ctx.UMSR47_Find(oldPlaced);
bag.clear();
ctx.UMSR47_SaveVision();
ctx.UMSR47_SaveTableSight();
ctx.RegionFromId=id=>id===7?replacement:null;
ctx.UMSR47_LoadVision();
assert(!ctx["UMS.Block"]);
assert(!live.has(oldPlaced));
assert.equal(ctx.umsr47Live[slot].area,replacement);
console.log("PASS stale placed identity is replaced before continuing");
