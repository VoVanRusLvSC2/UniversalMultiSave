// Run the actual named-grid transfers, including staged engine failures.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {visionRuntime} from "./vision-runtime.mjs";

const fixture=fileURLToPath(new URL("./test-vision-grid50.py",import.meta.url));
const src=execFileSync("python",["-c",
    'import sys,runpy;print(runpy.run_path(sys.argv[1])["runtime"])',fixture],
    {encoding:"utf8"}).replaceAll("\r","");
const {ctx,bag,placed,live}=visionRuntime(src);
const create=()=>ctx.UMSR47_VisRevealerCreate(1,placed);
const first=create();
ctx.gv_view[0][1]=first;
ctx.gv_view[1][3]=create();
ctx.UMSR47_SaveVision();
assert(!ctx["UMS.Block"]);
for(let run=0;run<100;run++){
    ctx.UMSR47_VisRevealerDestroy(ctx.gv_view[0][1]);
    ctx.gv_view[0][1]=null;
    ctx.gv_view[1][0]=create();
    ctx.UMSR47_VisRevealerEnable(ctx.gv_view[1][3],false);
    ctx.UMSR47_LoadVision();
    ctx.UMSR47_LoadVision();
    assert(!ctx["UMS.VerifyError"]&&!ctx["UMS.Block"]);
    assert.equal(live.size,2);
    assert.equal(ctx.gv_view[1][0],null);
    assert.notEqual(ctx.gv_view[0][1],ctx.gv_view[1][3]);
    for(const h of [ctx.gv_view[0][1],ctx.gv_view[1][3]]){
        assert(live.has(h)&&h!==first&&h.on);
        assert.equal(h.player,2);
        assert.equal(h.area,placed);
    }
}
const prior=[...live];
bag.set("IntSight47_1",1); // a valid entire-map recipe in a placed-only binding
ctx.UMSR47_LoadVision();
assert.match(ctx["UMS.Block"],/placed vision/);
assert(prior.every(h=>live.has(h)));
bag.set("IntSight47_1",4);
ctx["UMS.Block"]="";
ctx.gv_view[0][0]=ctx.VisRevealerCreate(1,placed); // engine-only, never registered
ctx.UMSR47_SaveVision();
assert.match(ctx["UMS.Block"],/Missing placed vision/);
console.log("PASS named vision sources x100, mapped owners, slot reuse, missing registration and foreign recipe");
