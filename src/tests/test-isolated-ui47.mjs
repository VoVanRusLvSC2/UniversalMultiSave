// Exercise the actual isolated dialog adapter, including its lifetime gate.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const code=["IsolatedUI","ExternalWidget"].map(file=>
    fs.readFileSync("ums_scenario/galaxy/"+file+".galaxy","utf8")
).join("\n").replace(/^void /gm,"function ")
 .replace(/\b(?:string|bool|int) (?=\w+[,)]|\w+,bool)/g,"")
 .replace(/^(\s*)(?:int|bool) /gm,"$1let ");
const bank=new Map(),table=new Map();
let active=true, enabled=false, image=false, denied=false, controls=0, reads=0;
function check(id){assert.equal(id,12);assert(active);reads++;}
const env={
    UMS_SaveInt:(k,v)=>bank.set(k,v),UMS_LoadInt:k=>bank.get(k)??0,
    UMS_SaveBool:(k,v)=>bank.set(k,v),UMS_LoadBool:k=>bank.get(k)??false,
    DataTableSetString:(_,k,v)=>table.set(k,v),DataTableValueExists:(_,k)=>table.has(k),
    IntToString:String,DialogIsEnabled:id=>{check(id);return enabled},
    DialogIsImageVisible:id=>{check(id);return image},
    DialogSetEnabled:(id,value)=>{check(id);if(!denied)enabled=value},
    DialogSetImageVisible:(id,value)=>{check(id);image=value},
    UMSX_Control:()=>{controls++},c_maxPlayers:3,c_playerTypeUser:1,c_playerStatusActive:1,
    PlayerType:()=>1,PlayerStatus:()=>1,UMS_GetMappedPlayer:p=>3-p,
    PlayerGroupSingle:p=>p,DialogIsVisible:(id,p)=>{check(id);return p===1},
    DialogSetVisible:(id,p,v)=>{check(id);assert.equal(v,p===2)}
};
vm.runInNewContext(code,env);
for (const invoke of [
    save=>env.UMSL_Widget("A",12,4,false,save),
    save=>env.UMSL47_ExternalWidget("A",12,false,save)
]){
    for(let i=0;i<100;i++){
        enabled=Boolean(i&1);image=Boolean(i&2);
        invoke(true);
        assert.equal(bank.get("AUID47"),1+2*(i&3));
        enabled=!enabled;image=!image;
        invoke(false);
        assert.deepEqual([enabled,image],[Boolean(i&1),Boolean(i&2)]);
        assert.equal(table.size,0);
    }
    bank.delete("AUID47");
    enabled=image=false;
    invoke(false);
    assert.deepEqual([enabled,image],[false,false]);
    bank.set("AUID47",2);
    invoke(false);
    assert.match(table.get("UMS.FieldReport"),/Invalid dialog flags/);
    table.clear();
    denied=true;bank.set("AUID47",7);
    invoke(false);
    assert.match(table.get("UMS.FieldReport"),/enabled mismatch/);
    denied=false;table.clear();
    active=false;
    table.set("UMS47.ExternalUIRetired",true);table.set("UMS.ui.retired.4",true);
    invoke(false);
    assert.match(table.get("UMS.FieldReport"),/lifetime ended/);
    invoke(true);
    active=true;table.clear();
    const before=reads;
    invoke(false);
    assert.equal(reads,before);
}
env.UMSL47_ExternalWidget("B",16,true,true);
assert.equal(controls,1);
assert(!bank.has("BUID47"));
console.log("PASS isolated and external dialogs x100 with remapped visibility, enabled, background, defaults, retirement and failed readback");

// The normal dialog codec has a separate image key. Old maps may lack it.
const panel=fs.readFileSync("mod/Presentation.galaxy","utf8")
    .match(/^void ums_panelIO\([^\n]+[^]*?^\}/m)[0]
    .replace(/^void ums_panelIO\(.+$/m,"function ums_panelIO(id,key,save) {")
    .replace(/^(\s*)(?:int|string|bool) /gm,"$1let ");
let texture="", reject=false;
const memory=new Map();
Object.assign(env,{
    ums_report:0,ums_prompt:0,ums_dialog:0,ums_progress:0,ums_shade:0,
    ums_overlayCount:0,ums_masked:false,ums_unverified:0,ums_panelsApplied:0,
    ums_dest:[0,2,1],ums_src:1,ums_sec:"UMS12_Staging",ums_num:String,
    ums_bit:b=>b?"1":"0",ums_fix:String,ums_put:(k,v)=>memory.set(k,v),
    ums_get:k=>memory.get(k)??"",StringWord:(s,n)=>s.split(" ")[n-1]??"",
    ums_i:(s,n)=>Number(s.split(" ")[n-1]),ums_f:(s,n)=>Number(s.split(" ")[n-1]),
    UMSX_BankKeyExists:(_,section,k)=>memory.has(k),
    UMSX_BankValueSetFromText(){},UMSX_BankValueGetAsText:()=>"",
    DialogGetImage:()=>texture,DialogSetImage:(_,v)=>{if(!reject)texture=v},
    DialogGetTitle:()=>"",DialogSetTitle(){},DialogIsFullscreen:()=>true,
    DialogSetTransparency(){},DialogGetTransparency:()=>0,
    DialogGetWidth:()=>64,DialogGetHeight:()=>64,DialogGetAnchor:()=>0,
    DialogGetOffsetX:()=>0,DialogGetOffsetY:()=>0,DialogGetRelativeAnchor:()=>0,
});
vm.runInNewContext(panel,env);
for (const section of ["UMS12_Staging","UMS12_Recovery"]){
    env.ums_sec=section;
    for(const start of ["","A.dds"]){
        texture=start;
        env.ums_panelIO(12,"a",true);
        texture="B.dds";
        env.ums_panelIO(12,"a",false);
        assert.equal(texture,start);
        memory.delete("imga");
        texture="legacy.dds";
        env.ums_panelIO(12,"a",false);
        assert.equal(texture,"legacy.dds");
    }
}
assert.equal(env.ums_unverified,0);
memory.set("imga","");
reject=true;
env.ums_panelIO(12,"a",false);
assert.equal(env.ums_unverified,1);
console.log("PASS dialog texture clears a future override, preserves missing keys and detects rejected writes");
