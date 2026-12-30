// Execute the Galaxy template against mock native dialogs. Stale IDs throw
// on every accessor so the epoch check cannot be bypassed by equal geometry.
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";
const template=fs.readFileSync(new URL("../ums_scenario/galaxy/ProviderWindow51.galaxy",import.meta.url),"utf8");
const tokens={siblings:"false",unknown:"false",key:"A11",entry:"CreateProviderUI",field:"hud.panel",width:"80",height:"55",anchor:"1",dx:"-1",dy:"-2",modal:"true",args:"80,55,1,-1,-2,true",image:'"art.dds"'};
const runtime=options=>Object.entries({...tokens,...options}).reduce((s,[key,value])=>s.replaceAll("@"+key,value),template)
    .replace(/^(?:void|bool) (UMSP\w+)\((?:int )?/gm,"function $1(")
    .replace(/^( *)(?:string|bool|int) /gm,"$1var ");
const objects=new Map(),table=new Map(),bank=new Map();
let number=7, calls=0, mapping=[0,1,2], destroyed=0, reuse=false;
const valid=id=>{assert(objects.has(id),"stale ID "+id);assert(!objects.get(id).foreign);return objects.get(id)};
function create(w,h,a,x,y,m) {
    const id=reuse?7:number++;
    assert(!objects.has(id),"duplicate publication");
    objects.set(id,{w,h,a,x,y,m,visible:[false,false,false],enabled:true,priority:0,channel:0});return id;
}
const env={
    hud:{panel:0},uxDialogEpoch:0,c_invalidDialogId:0,c_maxPlayers:3,c_playerTypeUser:1,c_playerStatusActive:1,
    CreateProviderUI(){calls++;env.hud.panel=create(80,55,1,-1,-2,true);env.DialogSetImage(env.hud.panel,"art.dds");},
    DialogCreate:create,DialogSetImage:(id,img)=>valid(id).img=img,
    DialogIsVisible:(id,p)=>valid(id).visible[p],DialogSetVisible:(id,p,value)=>{
        if (p===-1) valid(id).visible.fill(value);
        else valid(id).visible[p]=value;
    },
    DialogIsEnabled:id=>valid(id).enabled, DialogSetEnabled:(id,value)=>valid(id).enabled=value,
    DialogGetChannel:id=>valid(id).channel, DialogSetChannel:(id,c)=>valid(id).channel=c,
    DialogGetRenderPriority:id=>valid(id).priority, DialogSetRenderPriority:(id,p)=>{
        assert.notEqual(valid(id).priority,p,"must not reshuffle unchanged layer");
        valid(id).priority=p;
    },
    PlayerGroupAll:()=>-1,BoolToInt:Number,StringToInt:Number,StringWord:(s,n)=>s.split(" ")[n-1]??"",
    UMS_SaveString:(k,v)=>bank.set(k,v),UMS_LoadString:k=>bank.get(k)??"",
    DialogGetImage:id=>valid(id).img,DialogIsModal:id=>valid(id).m,DialogGetAnchor:id=>valid(id).a,
    DialogGetWidth:id=>valid(id).w,DialogGetHeight:id=>valid(id).h,DialogGetOffsetX:id=>valid(id).x,
    DialogGetOffsetY:id=>valid(id).y,DialogIsFullscreen:()=>false,DialogGetRelativeDialog:()=>0,
    UMSX_DialogDestroy:id=>{valid(id);objects.delete(id);destroyed++},UMSX_OverlayIndex:()=>-1,
    UMS_SaveInt:(k,v)=>bank.set(k,v),UMS_LoadInt:k=>bank.get(k)??0,
    PlayerType:()=>1,PlayerStatus:()=>1,UMS_GetMappedPlayer:p=>mapping[p],PlayerGroupSingle:p=>p,
    DataTableGetString:(_,k)=>table.get(k)??'',DataTableSetString:(_,k,v)=>table.set(k,v),IntToString:String
};
vm.runInNewContext(runtime({}),env);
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
assert.deepEqual([...first.values()],[2,7,3,"0 0 1",1]);
const later=create(11,12,1,0,0,false);
const originalOrder=[7,later];
for(let n=0;n<100;n++) {
    env.DialogSetVisible(env.hud.panel,1,false);
    load(absent);load(absent);
    assert.equal(env.hud.panel,0);
    assert.equal(valid(7).enabled,false);
    assert(valid(7).visible.every(v=>!v));
    assert.deepEqual(save(),absent);
    load(first);
    assert.equal(env.hud.panel,7);
    assert.equal(valid(7).enabled,true);
    assert.equal(valid(7).visible[1],true);
    assert.deepEqual([...objects.keys()],originalOrder);
}
valid(7).priority=-3;
valid(7).channel=4;
const layer=save();
reset();
objects.set(7,{foreign:true});
assert.deepEqual(save(),absent);
mapping=[0,2,1];
load(layer);
assert.equal(env.hud.panel,9);
assert.equal(valid(9).visible[2],true);
assert.equal(valid(9).visible[1],false);
assert.equal(valid(9).priority,-3);
assert.equal(valid(9).channel,4);
valid(9).channel=3;assert(!transfer(3));
load(layer);
load(absent);load(absent);
assert.equal(env.hud.panel,0);
assert.equal(destroyed,0);
enter();
assert.equal(destroyed,1);
assert(!objects.has(9));
assert.equal(env.hud.panel,10);
assert(objects.get(7).foreign);
const guard=fs.readFileSync(new URL("../ums_scenario/galaxy/ProviderObserver52.galaxy",import.meta.url),"utf8")
    .replace("@entry","Independent").replace("@observer","Observe").replaceAll("@key","A11").replace("void Observe","function Observe");
let observed=0;env.Independent=()=>observed++;vm.runInNewContext(guard,env);
env.Observe();const ambiguous=save();assert.equal(ambiguous.get("A11PO"),2);
reset();load(ambiguous);assert.equal(observed,1);
assert.match(table.get("UMS.FieldReport"),/order estimated/);assert.equal(save().get("A11PO"),2);
reset();reuse=true;enter();reset();enter(); // same numeric ID in two different epochs
assert.equal(calls,4);
load(first);assert.equal(calls,4);
assert.equal(valid(7).visible[2],true);
env.hud.panel=12;assert(!transfer(1));env.hud.panel=7;
mapping=[0,1,1];assert(!transfer(1));mapping=[0,1,2];
bank.delete("A11PS");assert(!transfer(1));
bank.set("A11PS",7);bank.set("A11PO",0);assert(!transfer(1));bank.set("A11PO",1);bank.set("A11PV",11);assert(!transfer(1));
bank.set("A11PV",3);bank.set("A11PL","0 1 1 extra");assert(!transfer(1));
bank.delete("A11PL");assert(!transfer(1));bank.set("A11PL","0 0 1");
bank.set("A11PV",3);valid(7).w=99;assert(!transfer(1));
assert.equal(destroyed,1);
reset();
// A clean checkpoint still lacks its physical slot when restored cold in
// another generation. A later save must preserve that ambiguity.
table.clear();env.hud.panel=0;env.umsp51A11Epoch=-1;env.umsp51A11PeerEpoch=-1;
vm.runInNewContext(runtime({siblings:"true"}),env);
bank.clear();for(const [k,v] of first)bank.set(k,v);
for(const phase of [1,2,3,0])assert(env.UMSP51A11Window(phase));
assert.match(table.get("UMS.FieldReport"),/order estimated/);
assert.equal(bank.get("A11PO"),2);
console.log("Provider window. 100 loads, tied order, observer, cold restore, reset, seat remap, absence and malformed payloads passed.");
