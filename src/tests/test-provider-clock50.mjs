// Execute the same native and logical clock helpers as a packed map.
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";

const tracked = fs.readFileSync("mod/tracked/Timers.galaxy","utf8");
const helper = name => {
    const start = tracked.indexOf(" "+name+"(");
    assert.ok(start>0);
    return tracked.slice(tracked.lastIndexOf("\n",start)+1,tracked.indexOf("\n}",start)+2);
};
const entries = ["UMSX_TimerIndex","UMSX_TimerGetDuration","UMSX_TimerGetElapsed",
    "UMSX_ProviderElapsed","UMSX_ObserveProvider"];
const source = entries.map(helper).join("\n")+"\n"+
    fs.readFileSync("ums_scenario/galaxy/ClockAge50.galaxy","utf8");
const saved = new Map();
const ctx = {
    uxCount:0,uxTimers:[],uxLoop:[],uxClock:[],uxPeriod:[],uxDormant:[],
    uxExpired:[],uxRestoredSlice:[],
    TimerGetDuration:t=>t.duration,TimerGetElapsed:t=>t.elapsed,
    UMS_SaveReal:(k,v)=>saved.set(k,v),UMS_LoadReal:k=>saved.get(k),
    DataTableSetString:(_,k,v)=>assert.fail(k+" "+v),
};
vm.runInNewContext(source.replace(/^(int|fixed|bool) /gm,"function ")
    .replace(/(?<=[(,])(timer|string|fixed|int) /g,"")
    .replace(/^    (int|fixed) /gm,"    let "),ctx);
const t = {duration:60,elapsed:20};
assert.ok(ctx.UMSX_ObserveProvider(t,60,1));
assert.ok(!ctx.UMSX_ObserveProvider(t,60,2));
assert.ok(!ctx.UMSX_ObserveProvider(t,100,1));
assert.ok(!ctx.UMSX_ObserveProvider({duration:12},60,1));
assert.ok(ctx.UMSF50_SaveAge("touch",t,15));
const idle = {duration:0,elapsed:0};
assert.ok(ctx.UMSX_ObserveProvider(idle,60,1));
assert.equal(ctx.uxCount,1);
for(let n=0;n<100;n++){
    t.duration=ctx.uxRestoredSlice[0]=40;
    t.elapsed=0;
    const stamp=ctx.UMSF50_LoadAge("touch",t);
    assert.equal(stamp,-5);
    assert.equal(ctx.UMSX_TimerGetElapsed(t),20);
    assert.equal(ctx.UMSX_TimerGetDuration(t),60);
    t.elapsed=2;
    assert.equal(ctx.UMSX_ProviderElapsed(t)-stamp,7);
    assert.equal(ctx.UMSX_TimerGetElapsed(t),22);
    assert.ok(ctx.UMSX_ObserveProvider(t,60,1));
    assert.ok(ctx.UMSF50_SaveAge("later",t,stamp));
    assert.equal(saved.get("later"),7);
    assert.equal(ctx.uxCount,1);
}
console.log("PASS provider clock adoption, raw ages and logical intervals x100");
