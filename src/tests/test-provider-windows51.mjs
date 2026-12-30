// Execute the Galaxy template against mock native dialogs. Stale IDs throw
// on every accessor so the epoch check cannot be bypassed by equal geometry.
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
const template=fs.readFileSync(new URL("../ums_scenario/galaxy/ProviderWindow51.galaxy",import.meta.url),"utf8");
const tokens={key:"A11",entry:"CreateProviderUI",field:"hud.panel",width:"80",height:"55",anchor:"1",dx:"-1",dy:"-2",modal:"true",args:"80,55,1,-1,-2,true",image:'"art.dds"'};
const code=Object.entries(tokens).reduce((s,[key,value])=>s.replaceAll("@"+key,value),template)
    .replace(/^(?:void|bool) (UMSP\w+)\((?:int )?/gm,"function $1(")
    .replace(/^( *)(?:string|bool|int) /gm,"$1var ");
const objects=new Map(),table=new Map(),bank=new Map();
let number=7, calls=0, mapping=[0,1,2], destroyed=0, reuse=false;
const valid=id=>{assert(objects.has(id),"stale ID "+id);assert(!objects.get(id).foreign);return objects.get(id)};
function create(w,h,a,x,y,m) {
    const id=reuse?7:number++;
    assert(!objects.has(id),"duplicate publication");
    objects.set(id,{w,h,a,x,y,m,visible:[false,false,false]});return id;
}
const env={
    hud:{panel:0},uxDialogEpoch:0,c_invalidDialogId:0,c_maxPlayers:3,c_playerTypeUser:1,c_playerStatusActive:1,
    CreateProviderUI(){calls++;env.hud.panel=create(80,55,1,-1,-2,true);env.DialogSetImage(env.hud.panel,"art.dds");},
    DialogCreate:create,DialogSetImage:(id,img)=>valid(id).img=img,
    DialogIsVisible:(id,p)=>valid(id).visible[p],DialogSetVisible:(id,p,value)=>valid(id).visible[p]=value,
    DialogGetImage:id=>valid(id).img,DialogIsModal:id=>valid(id).m,DialogGetAnchor:id=>valid(id).a,
    DialogGetWidth:id=>valid(id).w,DialogGetHeight:id=>valid(id).h,DialogGetOffsetX:id=>valid(id).x,
    DialogGetOffsetY:id=>valid(id).y,DialogIsFullscreen:()=>false,DialogGetRelativeDialog:()=>0,
    UMSX_DialogDestroy:id=>{valid(id);objects.delete(id);destroyed++},UMSX_OverlayIndex:()=>-1,
    UMS_SaveInt:(k,v)=>bank.set(k,v),UMS_LoadInt:k=>bank.get(k)??0,
    PlayerType:()=>1,PlayerStatus:()=>1,UMS_GetMappedPlayer:p=>mapping[p],PlayerGroupSingle:p=>p,
    DataTableSetString:(_,k,v)=>table.set(k,v),IntToString:String
};
vm.runInNewContext(code,env);
const transfer=env.UMSP51A11Window,enter=env.UMSP51A11Publish;
const reset=()=>{env.uxDialogEpoch++;objects.clear()};
const save=()=>{bank.clear();assert(transfer(0));return new Map(bank)};
const load=record=>{
    bank.clear();for(const [k,v] of record)bank.set(k,v);
    for(const phase of [1,2,3])assert(transfer(phase),JSON.stringify([...table]));
};
const absent=save();
reset();enter();assert.equal(env.hud.panel,7);
env.DialogSetVisible(7,1,true);
const first=save();
assert.deepEqual([...first.values()],[2,7,3]); // phase marker, player mask and visibility
for(let n=0;n<100;n++) {
    env.DialogSetVisible(env.hud.panel,1,false);
    load(first);
    assert.equal(valid(7).visible[1],true);
    assert.equal(objects.size,1);
}
reset();
objects.set(7,{foreign:true});
assert.deepEqual(save(),absent);
mapping=[0,2,1];
load(first);
assert.equal(env.hud.panel,8);
assert.equal(valid(8).visible[2],true);
assert.equal(valid(8).visible[1],false);
load(absent);load(absent);
assert.equal(env.hud.panel,0);
assert.equal(destroyed,1);
assert(objects.get(7).foreign);
reset();reuse=true;enter();reset();enter(); // same numeric ID in two different epochs
assert.equal(calls,3);
load(first);assert.equal(calls,3);
assert.equal(valid(7).visible[2],true);
env.hud.panel=12;assert(!transfer(1));env.hud.panel=7;
mapping=[0,1,1];assert(!transfer(1));mapping=[0,1,2];
bank.delete("A11PS");assert(!transfer(1));
bank.set("A11PS",7);bank.set("A11PV",11);assert(!transfer(1));
bank.set("A11PV",3);valid(7).w=99;assert(!transfer(1));
assert.equal(destroyed,1);
console.log("Provider window. 100 loads, reset, reassignment, seat remap, absence and malformed payloads passed.");
