// Exercise the emitted transition routines, including the mod's real fade
// journal. Mock only engine calls, the physical bank, and the control loop.
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";

const read = file => fs.readFileSync(new URL("../" + file, import.meta.url), "utf8");
const routines = read("mod/tracked/Registry.galaxy");
const code = [
    routines.slice(routines.indexOf("fixed UMSX_FadeValue("), routines.indexOf("// Keep only the latest operation")),
    ...["TransparentSeed50","TransparentCurve50","TransparentLayout49"].map(n => read("ums_scenario/galaxy/" + n + ".galaxy"))
].join("\n").replace(/^(?:int|fixed|bool|void) UMS/gm, "function UMS")
    .replace(/\b(?:string|playergroup|fixed|bool|int) (?=\w+[,)]|\w+,bool)/g, "")
    .replace(/^(\s*)(?:int|string|fixed|bool|playergroup) /gm, "$1let ");
let now=0, mapped=1;
const table=new Map(), bank=new Map(), displayed=new Map();
const env={
    c_maxPlayers:3,c_playerTypeUser:1,c_playerStatusActive:1,uxHeld:true,uxSkipped:0,uxReplayed:0,
    IntToString:String, PlayerGroupSingle:p=>p, PlayerGroupHasPlayer:(pg,p)=>pg===p,
    PlayerType:()=>1, PlayerStatus:()=>1, GameGetMissionTime:()=>now, UMS_GetMappedPlayer:p=>p===1?mapped:3-mapped,
    DataTableValueExists:(_,k)=>table.has(k), DataTableValueRemove:(_,k)=>table.delete(k),
    DataTableSetFixed:(_,k,v)=>table.set(k,v), DataTableGetFixed:(_,k)=>table.get(k)??0,
    DataTableSetString:(_,k,v)=>table.set(k,v), DataTableGetString:(_,k)=>table.get(k)??"",
    UMS_SaveInt:(k,v)=>bank.set(k,v), UMS_LoadInt:k=>bank.get(k)??0,
    UMS_SaveReal:(k,v)=>bank.set("F"+k,v), UMS_LoadReal:k=>bank.get("F"+k)??0,
    UMS_SaveBool:(k,v)=>bank.set("B"+k,v), UMS_LoadBool:k=>bank.get("B"+k)??false,
    libA55E0401_gf_GuiGet:k=>bank.get(k)?"1":"0", UMSX_FadePayload:()=>true,
    DialogControlFadeTransparency:(id,p,d,v)=>displayed.set(p,v), DialogControlGetType:()=>4,
    UMSX_Control(key,id,save) {
        const seat=save?1:mapped;
        env.UMSX_FadeIO(key+"u1","UMS.fade."+id+"."+seat,id,seat,save);
    }
};
vm.runInNewContext(code,env);
const record=phase=>env.UMSF50_Opacity("k",12,4,"UI/Layer",phase);
const fade=(p,delay,value)=>env.UMSX_Fade(env.UMSF50_TransparentId(12),p,delay,value);
const capture=()=>{
    bank.clear();
    env.UMS_SaveBool("kLive",true);
    env.UMS_SaveInt("kSeats48",3);
    env.UMS_SaveInt("ku1Type",5);
    env.UMSX_Control("k",12,true);
    assert(record(0));
};
table.set("UMS.xml.12","UI/Layer");
capture();
fade(1,0,20);
env.UMSF49_RestoreTransparent("k",12);
assert.equal(displayed.get(1),100);
assert(record(2));
fade(1,10,0);
now=5;
capture();
assert.equal(bank.get("Fku1now"),50);
mapped=2;
for(let i=0;i<100;i++){
    now+=7;
    fade(2,0,72);
    assert(record(1));
    env.UMSF49_RestoreTransparent("k",12);
    assert(record(2));
    assert.equal(displayed.get(2),50);
    now+=2.5;
    fade(2,5,80);
    assert.equal(table.get("UMS.fade.12.2S"),25);
}
assert(!record(2));
bank.delete("kCurve50");
assert(!record(1));
console.log("Transparent XML rollback, seat mapping, interruption and 100 repeated loads passed.");
