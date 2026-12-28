import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {visionRuntime} from "./vision-runtime.mjs";

const fixture=fileURLToPath(new URL("./test-vision-id50.py",import.meta.url));
const src=execFileSync("python",["-c",
    'import sys,runpy;print(runpy.run_path(sys.argv[1])["empty_runtime"])',fixture],
    {encoding:"utf8"}).replaceAll("\r","");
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
