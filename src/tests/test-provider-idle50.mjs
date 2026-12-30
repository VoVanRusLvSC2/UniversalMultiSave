// An idle timer may report either value for TimerIsPaused. A temporary
// freeze treats both as paused. Only the native flag describes the handle.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const read = f => fs.readFileSync(f,"utf8").replaceAll("\r\n","\n");
const text = read("ums_scenario/galaxy/ProviderClock50.galaxy");
const phase = name => text.split("// @"+name+"\n")[1].split("// @")[0].trim();
const tracked = read("mod/tracked/Timers.galaxy");
const idle = tracked.split("void UMSX_Timer(string key,timer t,bool save) {")[1].split("\n    else {")[0];
const snapshot = read("ums_scenario/galaxy/TimerSnapshot.galaxy").replaceAll("@timer","t");
const run = code => code.replaceAll("$timer","t").replaceAll("$period","60.0")
    .replaceAll("$clock","1").replaceAll("$proof","throw Error('wrong branch')");
const src = run(String.raw`
function remember(key,t,save) {
${idle.replace('int i;', 'let i;')}
}
function capture(t,k) {
${phase('capture')}
    remember(k,t,true);
    UMS_SaveInt(k,1);
${snapshot}
}
function valid(k) { return (${phase('validate')}); }
function load(t,k) {
${phase('prepare')}
${phase('restore')}
    return t;
}`);
for (const paused of [false,true]) {
    const bank = new Map(), held = new Set();
    const create = ()=>({duration:0,paused});
    const save = (k,v)=>bank.set(k,v);
    const get = k=>bank.get(k);
    const ctx = {
        uxCount:0, UMSX_TimerIndex:()=>0, UMSX_ObserveProvider:()=>true,
        UMSX_TimerGetDuration:t=>t.duration, TimerGetDuration:t=>t.duration,
        UMSX_TimerGetElapsed:()=>0, UMSX_TimerGetRemaining:()=>0,
        UMSX_Expired:()=>false, UMSX_Dormant:()=>false,
        UMSX_HoldTimer:t=>held.add(t), UMSX_TimerIsPaused:t=>t.paused,
        UMSX_TimerPaused:t=>held.has(t)||t.paused,
        UMSX_RetirePrivateTimer:t=>held.delete(t), TimerCreate:create,
        UMS_SaveInt:save, UMS_SaveReal:save, UMS_SaveBool:save,
        UMS_LoadInt:get, UMS_LoadReal:get, UMS_LoadBool:get,
        libA55E0401_gf_GuiGet:k=>bank.has(k.slice(1))?"present":"",
        DataTableSetString:(_,k,v)=>assert.fail(k+" "+v),
    };
    vm.runInNewContext(src,ctx);
    let timer = create();
    for(let i=0;i<100;i++){
        held.add(timer); // the global freeze may precede the field sweep
        ctx.capture(timer,"key");
        assert.ok(ctx.valid("key"));
        assert.equal(get("keyIdlePause"),paused);
        timer.duration=60;
        const next=ctx.load(timer,"key");
        assert.notEqual(next,timer);
        assert.equal(next.duration,0);
        assert.equal(next.paused,paused);
        timer=next;
    }
    bank.delete("keyIdlePause");
    assert.equal(ctx.valid("key"),false);
}
console.log("PASS provider idle, both pause flags, rollback before start x100 and missing records");
