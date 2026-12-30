// Execute the same native and logical clock helpers as a packed map.
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";

const tracked = [
    "mod/tracked/Timers.galaxy",
    "ums_scenario/galaxy/ProviderTime50.galaxy",
    "ums_scenario/galaxy/ClockAge50.galaxy",
].map(file=>fs.readFileSync(file,"utf8")).join("\n").replaceAll("\r\n","\n");
// Test the same implementations the game receives. Never execute arbitrary
// author code from a supplied script in the test harness.
const packed = process.argv[2] && fs.readFileSync(process.argv[2],"utf8").replaceAll("\r\n","\n");
const helper = name => {
    const start = tracked.search(new RegExp("^(int|fixed|bool) "+name+"\\(","m"));
    assert.ok(start>=0, name);
    const end = tracked.indexOf("\n}",start);
    assert.ok(end>start, name);
    const body = tracked.slice(start,end+2);
    if(packed) assert.ok(packed.includes(body), "Missing or rewritten "+name);
    return body;
};
const entries = ["UMSX_TimerIndex","UMSX_TimerGetDuration","UMSX_TimerGetElapsed",
    "UMSX_ProviderElapsed","UMSX_ObserveProvider","UMSF50_SaveAge","UMSF50_CheckAge","UMSF50_LoadAge"];
const source = entries.map(helper).join("\n");
const saved = new Map();
const ctx = {
    libA55E0401_gf_GuiGet:k=>saved.has(k.slice(1))?"value":"",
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
assert.throws(()=>ctx.UMSF50_CheckAge("touch",t),/Invalid provider clock record/);
assert.ok(ctx.UMSF50_SaveAge("touch",t,15));
assert.ok(ctx.UMSF50_CheckAge("touch",t));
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
