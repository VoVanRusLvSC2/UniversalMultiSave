// Execute the mod's real caption codec with a clock and native setter log.
// No map script is evaluated by Node.
import assert from "node:assert/strict";
import { trackedSource } from "./tracked-source.mjs";
import { stockControls } from "./stock-controls.mjs";

const { game: g, createWindow, createChild, state, seat, table, load } = stockControls();
load(trackedSource, "UMSX_libNtve_gf_SetDialogItemText UMSX_libNtve_gf_SetDialogItemTextWriteout UMSX_libNtve_gf_SetDialogItemTextWriteoutDuration");
const mode = g.c_triggerControlPropertyTextWriteout;
const duration = g.c_triggerControlPropertyTextWriteoutDuration;
let now = 0;
g.GameGetMissionTime = () => now;
const calls = [];
const text = g.DialogControlSetPropertyAsText;
g.DialogControlSetPropertyAsText = (id,prop,pg,value) => {
    for (const p of pg) {
        const s = seat(id,p);
        calls.push([p, value, s[mode], s[duration]]);
    }
    text(id,prop,pg,value);
};
const label = () => createChild(createWindow(),g.c_triggerControlTypeLabel);
const configure = (id,p,seconds,caption) => {
    g.UMSX_libNtve_gf_SetDialogItemTextWriteout(id,true,[p]);
    g.UMSX_libNtve_gf_SetDialogItemTextWriteoutDuration(id,seconds,[p]);
    g.UMSX_libNtve_gf_SetDialogItemText(id,caption,[p]);
};
const io = (id,key,p,save) => g.UMSX_Properties(key,"UMS.ui."+id+"."+p,id,p,[p],save);
const original = label();
configure(original,1,1,"first");
configure(original,2,4,"second");
now = 1.5;
g.uxSceneFrozen = true;
g.uxSceneStamp = now;
now += 40;
io(original,"A",1,true);
io(original,"B",2,true);
assert.equal(state.bank.get("FAPropLeft55"),0);
assert.equal(state.bank.get("FBPropLeft55"),2.5);
const snapshot = new Map(state.bank);
for(let i=0;i<100;i++) {
    state.bank = new Map(snapshot);
    const target = i%2 ? original : label();
    state.swap = i%3!==0;
    const a = g.UMS_GetMappedPlayer(1), b = g.UMS_GetMappedPlayer(2);
    configure(target,a,20,"future");
    configure(target,b,20,"discard");
    calls.length=0;
    for(const [key,p] of [["A",a],["B",b]]) {
        assert(g.UMSX_ControlPayload(key));
        io(target,key,p,false);
    }
    assert.deepEqual(calls,[[a,"first",false,1],[b,"second",true,2.5]]);
    io(target,"again",b,true);
    assert.equal(state.bank.get("FagainPropLeft55"),2.5);
    // A normal subsequent action still uses the author's full duration.
    g.UMSX_libNtve_gf_SetDialogItemText(target,"",[b]);
    assert.deepEqual(calls.at(-1),[b,"",true,4]);
    io(target,"fresh",b,true);
    assert.equal(state.bank.get("FfreshPropLeft55"),4);
    g.UMSX_libNtve_gf_SetDialogItemText(target,"next",[a]);
    assert.deepEqual(calls.at(-1),[a,"next",true,1]);
}
state.bank=new Map(snapshot);
const live=label();
io(live,"B",1,false);
g.uxWriteoutHeld55+=now-g.uxSceneStamp;
g.uxSceneFrozen=false;
now+=1;
io(live,"later",1,true);
assert.equal(state.bank.get("FlaterPropLeft55"),1.5);
now+=2;
io(live,"done",1,true);
assert.equal(state.bank.get("FdonePropLeft55"),0);
for(const [key,v] of [["FBPropLeft55",-1],["FBPropLeft55",5],["FBPropLeft55",null],
    ["BBPropTimed55",null],["BBProp67108864",false]]) {
    state.bank=new Map(snapshot);
    if(v===null) state.bank.delete(key);
    else state.bank.set(key,v);
    assert.equal(g.UMSX_ControlPayload("B"),false,key);
}
// UMS12 banks without timing metadata still use the legacy playback path.
state.bank=new Map(snapshot);
state.bank.delete("BBPropTimed55");
state.bank.delete("FBPropLeft55");
assert(g.UMSX_ControlPayload("B"));
io(live,"B",1,false);
assert.deepEqual(calls.at(-1),[1,"second",true,4]);
g.UMSX_libNtve_gf_SetDialogItemTextWriteout(live,false,[1]);
assert(!table.has("UMS.ui."+live+".1PropWrite55"));
console.log("PASS caption timing x100, mapped seats, frozen IO, resave, next action, corrupt and legacy records");
