import {trackedSource} from "./tracked-source.mjs";
// Exercise tracked unit attachments across host replacement and ID reuse.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const src=trackedSource;
const body=src.slice(src.indexOf("int uxDialogEpoch;"),src.indexOf("void UMSX_DialogControlSetVisible("))
    .replace("int uxDialogEpoch;","var uxDialogEpoch=0;")
    .replace(/^void (\w+)\(([^)]*)\)/gm,(_,name,args)=>"function "+name+"("+args.replace(/\b(?:int|unit|string|bool) /g,"")+")")
    .replace(/^    (int|unit|string) /gm,"    let ");
const table=new Map(), slots=new Map();
let bank,call,full=false,parent=0;
const e={
    IntToString:String,StringToInt:Number,StringWord:(s,i)=>s.split(" ")[i-1]??"",
    DataTableValueRemove:(_,key)=>table.delete(key),DataTableValueExists:(_,key)=>table.has(key),
    UMS_SaveUnit:(key,u)=>bank.set(key,u.slot),UMS_LoadUnit:key=>slots.get(bank.get(key)),
    UMS_SaveString:(key,v)=>bank.set(key,v),UMS_LoadString:key=>bank.get(key)??"",
    libA55E0401_gf_GuiUid:u=>u.slot,UnitIsValid:u=>!u.invalid,UnitIsAlive:u=>!u.dead,
    DialogIsFullscreen:()=>full,DialogGetRelativeDialog:()=>parent
};
for(const t of ["String","Int","Bool","Unit"]){
    e["DataTableSet"+t]=(_,key,val)=>table.set(key,val);
    e["DataTableGet"+t]=(_,key)=>table.get(key);
}
for(const t of ["DialogDestroy","DialogDestroyAll","DialogSetPosition","DialogSetPositionRelative",
                 "DialogSetPositionRelativeToUnit","DialogSetPositionRelativeToUnitWithAnchor"]){
    e[t]=(...args)=>{call=[t,...args];};
}
vm.runInNewContext(body,e);
const plain="DialogSetPositionRelativeToUnit";
for(let i=0;i<100;i++){
    bank=new Map();
    const host={slot:8,tag:i}, replacement={slot:8,tag:i+1};
    const op=plain+(i%2?"WithAnchor":"");
    const args=i%2?["Slot 1",5,-42,0]:["",-10,87];
    e["UMSX_"+op](11,host,...args);
    e.UMSX_DialogMountIO("a",11,true);
    assert.equal(bank.get("Mount47a"),8);
    slots.set(8,replacement);
    e.UMSX_DialogSetPosition(11,1,1,2);
    e.UMSX_DialogMountIO("a",12,false);
    assert.deepEqual(call,[op,12,replacement,...args]);
    // Resaving the restored binding must use the replacement, not the old host.
    host.dead=true;bank=new Map();
    e.UMSX_DialogMountIO("b",12,true);
    assert.equal(bank.get("Mount47b"),8);
    slots.clear();call=null;
    e.UMSX_DialogMountIO("b",12,false);
    assert.match(table.get("UMS.VerifyError"),/Invalid dialog attachment/);
    assert.equal(call,null);
}
for(const operation of ["DialogSetPosition","DialogSetPositionRelative","DialogDestroy","DialogDestroyAll"]){
    bank=new Map();
    e["UMSX_"+plain](12,{slot:8},"Origin",1,2);
    e["UMSX_"+operation](12,1,1,1,1,1);
    e.UMSX_DialogMountIO("a",12,true);
    assert.equal(bank.size,0);
}
bank=new Map();
e["UMSX_"+plain](12,{slot:0},"Origin",1,2);
e.UMSX_DialogMountIO("a",12,true);
assert.equal(bank.size,0);
assert.match(table.get("UMS.FieldReport"),/unavailable/);
console.log("PASS unit dialog mounts x100, alternate anchor, changed host and ID, missing, detached and unindexed");
