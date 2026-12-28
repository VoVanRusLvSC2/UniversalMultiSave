import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {visionRuntime} from "./vision-runtime.mjs";

const fixture=fileURLToPath(new URL("./test-vision-id50.py",import.meta.url));
const [src,source,multi]=JSON.parse(execFileSync("python",["-c",
    'import sys,runpy,json;d=runpy.run_path(sys.argv[1]);print(json.dumps([d[k+"_runtime"] for k in ("empty","entire","multi")]))',fixture],
    {encoding:"utf8"}).trim().split("\n").at(-1));
const {ctx,bag,placed,live}=visionRuntime(src);
const other={id:8};
ctx.RegionFromId=id=>id===7?placed:other;
const beam=Array(4).fill(null);
const unused=[null,null];
ctx.gv_actor={beam,unused};
const create=()=>ctx.UMSR47_VisRevealerCreate(1,placed);
beam[0]=create();
beam[1]=create();
ctx.UMSR47_VisRevealerDestroy(beam[1]);
beam[2]=create(); // registry slot reuse must not revive the abandoned reference
ctx.UMSR47_SaveVision();
assert(!ctx["UMS.Block"]);
for(let run=0;run<100;run++){
    ctx.UMSR47_VisRevealerDestroy(beam[0]);
    beam[3]=create();
    unused[0]=beam[3];
    ctx.UMSR47_LoadVision();
    ctx.UMSR47_LoadVision();
    assert(!ctx["UMS.VerifyError"]&&!ctx["UMS.Block"]);
    assert.equal(live.size,2);
    assert.equal(beam[1],null);
    assert.deepEqual(unused,[null,null]);
    assert.equal(beam[3],null);
    assert(ctx.umsr50Retired0.every(h=>h===null));
    for(const h of [beam[0],beam[2]]) {
        assert(live.has(h)&&h.on);
        assert.equal(h.player,2);
        assert.equal(h.area,placed);
    }
}
const prior=[...live];
for(const value of [1,undefined]){
    if(value) bag.set("IntSightRef1_",value);
    else bag.delete("IntSightRef1_");
    ctx.UMSR47_LoadVision();
    assert.match(ctx["UMS.Block"],/Unexpected vision binding/);
    assert(prior.every(h=>live.has(h)));
    ctx["UMS.Block"]="";
}
bag.set("IntSightRef1_",0);
bag.set("IntSight47_1",5);
ctx.UMSR47_LoadVision();
assert.match(ctx["UMS.Block"],/placed vision/);
assert(prior.every(h=>live.has(h)));
ctx["UMS.Block"]="";
unused[1]=beam[0];
ctx.UMSR47_SaveVision();
assert.match(ctx["UMS.Block"],/Unexpected vision source/);
unused[1]=null;
ctx["UMS.Block"]="";
beam[3]=ctx.VisRevealerCreate(1,placed);
ctx.UMSR47_SaveVision();
assert.match(ctx["UMS.Block"],/Missing placed vision/);
console.log("PASS stale references, slot reuse, 100 rollbacks, substituted region and untracked source");

const world=visionRuntime(source);
const map=world.ctx;
const fields=Array(4).fill(null);
map.gv_actor={beam:fields};
fields[2]=map.UMSR47_VisRevealerCreate(1,map.UMSR47_RegionEntireMap());
map.UMSR47_VisRevealerEnable(fields[2],false);
map.UMSR47_SaveVision();
assert(!map["UMS.Block"]);
for(let run=0;run<100;run++){
    map.UMSR47_VisRevealerEnable(fields[2],true);
    fields[1]=map.UMSR47_VisRevealerCreate(1,world.placed);
    map.UMSR47_LoadVision();
    map.UMSR47_LoadVision();
    assert(!map["UMS.Block"]&&!map["UMS.VerifyError"]);
    assert.equal(world.live.size,1);
    assert.equal(fields[1],null);
    assert.equal(fields[2].player,2);
    assert.equal(fields[2].on,false);
    assert(fields[2].area.world);
}
const savedHandle=fields[2];
world.bag.set("IntSight47_1",4);
map.UMSR47_LoadVision();
assert.match(map["UMS.Block"],/placed vision/);
assert.equal(fields[2],savedHandle);
assert(world.live.has(savedHandle));
console.log("PASS whole-map source, seat swap, disabled state, wrong area and repeated reloads x100");

const grid=visionRuntime(multi);
const g=grid.ctx;
const regions=[grid.placed,{id:8},{id:9}];
g.RegionFromId=id=>regions[id-7];
const cells=Array(4).fill(null);
g.gv_actor={beam:cells};
cells[1]=g.UMSR47_VisRevealerCreate(1,regions[0]);
cells[2]=g.UMSR47_VisRevealerCreate(1,regions[1]);
cells[3]=g.UMSR47_VisRevealerCreate(1,regions[0]);
g.UMSR47_VisRevealerDestroy(cells[3]);
g.UMSR47_SaveVision();
assert(!g["UMS.Block"]);
for(let run=0;run<100;run++){
    g.UMSR47_VisRevealerDestroy(cells[1]);
    cells[3]=g.UMSR47_VisRevealerCreate(1,regions[2]);
    g.UMSR47_LoadVision();
    g.UMSR47_LoadVision();
    assert(!g["UMS.VerifyError"]&&!g["UMS.Block"]);
    assert.equal(grid.live.size,2);
    assert.equal(cells[1].area,regions[0]);
    assert.equal(cells[2].area,regions[1]);
    assert.equal(cells[3],null);
}
const previous=cells.slice();
grid.bag.set("IntSight47_2",6);
g.UMSR47_LoadVision();
assert.match(g["UMS.Block"],/placed vision/);
assert(previous.every((h,i)=>h===cells[i]));
g["UMS.Block"]="";
cells[1]=g.UMSR47_VisRevealerCreate(1,regions[2]);
g.UMSR47_SaveVision();
assert.match(g["UMS.Block"],/Missing placed vision/);
console.log("PASS multi-placement release, slot reuse, 100 rollbacks and foreign region rejection");
