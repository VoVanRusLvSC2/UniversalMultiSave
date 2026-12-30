// Exercise the actual handle codec without touching profile data.
import fs from "node:fs";
import vm from "node:vm";
import assert from "node:assert/strict";

const source=fs.readFileSync("ums_scenario/galaxy/BankReference.galaxy","utf8")
    .replaceAll("@last","1")
    .replace("@encode",'if(name=="Known"){return 1;}')
    .replace("@decode",'if(key==1){return BankLoad("Known",player);}')
    .replace(/^(int|bool|void|bank) /gm,"function ")
    .replace(/(?<=[(,])(bank|string) /g,"")
    .replace(/^    (int|string) /gm,"    let ");
const data=new Map(), opened=[], errors=[];
const ctx={
    c_maxPlayers:16, BankPlayer:x=>x.owner, BankName:x=>x.name,
    libA55E0401_gv_ums_backup:false,libA55E0401_gv_ums_reverting:false,
    libA55E0401_gv_ums_src: {}, libA55E0401_gv_ums_sec: "slot",
    UMSX_BankKeyExists:(_,section,key)=>section==="slot" && key.startsWith("I") && data.has(key.slice(1)),
    UMS_SaveInt:(k,v)=>data.set(k,v),UMS_LoadInt:k=>data.get(k)??0,
    DataTableSetString:(_,k,v)=>errors.push([k,v]),
    UMS_GetMappedPlayer:p=>p===1?3:p,
    BankLoad:(name,owner)=>{opened.push(name);return {name,owner};}
};
vm.runInNewContext(source,ctx);
const k="field_1", removed={name:"",owner:1}, live={name:"",owner:3};
ctx.UMS47_bankSave(k,removed);
assert.equal(data.get(k),3);
assert.equal(ctx.UMS47_bankValid(k,live),true);
assert.equal(ctx.UMS47_bankLoad(k,live),live);
assert.equal(ctx.UMS47_bankMatches(k,live),true);
assert.equal(ctx.UMS47_bankMatches(k,removed),false);
for(const wrong of [null,removed,{name:"Known",owner:3},{name:"Other",owner:3}]){
    assert.equal(ctx.UMS47_bankValid(k,wrong),false);
}
ctx.UMS47_bankSave(k,null);
assert.equal(ctx.UMS47_bankLoad(k,live),null);
assert.equal(ctx.UMS47_bankMatches(k,null),true);
assert.equal(ctx.UMS47_bankMatches(k,live),false);
assert.deepEqual(opened,[]);
ctx.UMS47_bankSave(k,{name:"Known",owner:1});
assert.deepEqual(ctx.UMS47_bankLoad(k,null),{name:"Known",owner:3});
assert.equal(ctx.UMS47_bankMatches(k,{name:"Known",owner:3}),true);
for(const wrong of [null,{name:"Known",owner:1},{name:"Other",owner:3}]){
    assert.equal(ctx.UMS47_bankMatches(k,wrong),false);
}
data.delete(k+"Owner");
assert.equal(ctx.UMS47_bankValid(k,null),false);
assert.equal(ctx.UMS47_bankLoad(k,null),null);
assert.equal(ctx.UMS47_bankMatches(k,{name:"Known",owner:0}),false);
data.set(k+"Owner",0);
assert.equal(ctx.UMS47_bankValid(k,null),true);
ctx.UMS47_bankSave(k,{name:"Other",owner:1});
assert.equal(errors.length,1);
assert.deepEqual(opened,["Known"]);
for(const owner of [-1,16]){
    ctx.UMS47_bankSave("invalid",{name:"Known",owner});
    assert.equal(data.has("invalid"),false);
    data.set(k+"Owner",owner);
    assert.equal(ctx.UMS47_bankLoad(k,null),null);
}
assert.equal(errors.length,3);
data.set(k+"Owner",0);
data.set(k,4);
assert.equal(ctx.UMS47_bankValid(k,live),false);
assert.deepEqual(opened,["Known"]);
console.log("PASS unnamed bank references require the same live field and mapped owner, unknown names remain blocked");

// Use the mod's real reservation and cleanup routines for both emergency paths.
const table=new Map();
const staging=new Map();
const scratch=fs.readFileSync("mod/tracked/Banks.galaxy","utf8");
const reserve=["UMSX_Reserve","UMSX_FreeRecovery","UMSX_BankKeyExists"].map(name=>
    scratch.match(new RegExp("^(?:bool|void) "+name+"\\([^]*?^\\}","m"))[0]).join("\n")
    .replace(/^(bool|void) /gm,"function ")
    .replace(/(?<=[(,])(bank|string) /g,"")
    .replace(/^    string /gm,"    let ");
const section=()=>ctx.libA55E0401_gv_ums_sec;
const page=s=>s==="UMS12_Staging"?staging:data;
Object.assign(ctx,{
    uxRecoveryCount:0,IntToString:String,c_dataTypeBank:7,
    DataTableValueExists:(_,key)=>table.has(key),
    DataTableValueType:(_,key)=>table.get(key)?.type,
    DataTableSetBank:(_,key,value)=>table.set(key,{type:7,value}),
    DataTableGetBank:(_,key)=>{assert.equal(table.get(key).type,7);return table.get(key).value;},
    DataTableSetString:(_,key,value)=>{
        if(key==="UMS.Block") errors.push([key,value]);
        else table.set(key,{type:1,value});
    },
    DataTableGetString:(_,key)=>table.get(key).value,
    DataTableValueRemove:(_,key)=>table.delete(key),
    UMS_GetMappedPlayer:p=>p,
    UMSX_FindPart:source=>source,
    BankKeyExists:(_,s,key)=>key.startsWith("I") && page(s).has(key.slice(1)),
    UMS_SaveInt:(key,value)=>{
        if(section()==="UMS12_Recovery") {
            assert(ctx.UMSX_Reserve("I"+key));
            ctx.DataTableSetString(true,"UMS.ram.I"+key,String(value));
        } else page(section()).set(key,value);
    },
    UMS_LoadInt:key=>section()==="UMS12_Recovery"
        ? Number(table.get("UMS.ram.I"+key)?.value??0)
        : page(section()).get(key)??0,
});
vm.runInNewContext(reserve,ctx);
for(const scratchSection of ["UMS12_Recovery","UMS12_Staging"]) {
    for(const target of [null,{name:"Known",owner:1}]) {
        const peer={name:"",owner:1};
        const other="field_2";
        const previousErrors=errors.length;
        data.clear();
        staging.clear();
        ctx.libA55E0401_gv_ums_sec=scratchSection;
        ctx.libA55E0401_gv_ums_backup=true;
        ctx.UMS47_bankSave(k,removed);
        ctx.UMS47_bankSave(other,peer);
        ctx.libA55E0401_gv_ums_backup=false;
        assert.equal(ctx.uxRecoveryCount,scratchSection==="UMS12_Recovery"?6:2);
        assert.equal(ctx.UMS_LoadInt(k),3);
        assert.equal(ctx.UMS_LoadInt(k+"Owner"),1);
        if(staging.size) assert.deepEqual([...staging.values()],[3,1,3,1]);
        // The selected checkpoint must never consult the recovery index.
        ctx.libA55E0401_gv_ums_sec="slot";
        ctx.UMS47_bankSave(k,removed);
        assert(!ctx.UMS47_bankValid(k,null));
        data.clear();
        ctx.UMS47_bankSave(k,target);
        assert(ctx.UMS47_bankValid(k,removed));
        const replaced=ctx.UMS47_bankLoad(k,removed);
        assert.deepEqual(replaced,target);
        assert(ctx.UMS47_bankMatches(k,replaced));
        // A later restore failure must recover the exact original object.
        ctx.libA55E0401_gv_ums_sec=scratchSection;
        ctx.libA55E0401_gv_ums_reverting=true;
        const n=opened.length;
        assert.equal(ctx.UMS47_bankLoad(k,replaced),removed);
        assert.equal(ctx.UMS47_bankLoad(other,removed),peer);
        assert(!ctx.UMS47_bankMatches(k,peer));
        assert(ctx.UMS47_bankMatches(k,removed));
        assert.equal(opened.length,n);
        assert.equal(errors.length,previousErrors);
        ctx.libA55E0401_gv_ums_reverting=false;
        ctx.UMSX_FreeRecovery();
        assert.equal(table.size,0);
        assert.equal(ctx.UMS47_bankRetained(k),null);
    }
}
console.log("PASS rollback retains exact unnamed handles across null and named replacements in both emergency paths");

ctx.libA55E0401_gv_ums_backup=true;
ctx.libA55E0401_gv_ums_sec="UMS12_Recovery";
const put=ctx.DataTableSetBank;
ctx.DataTableSetBank=(_,key,value)=>table.set(key,{type:1,value});
data.clear();
ctx.UMS47_bankSave(k,removed);
assert.match(errors.at(-1)[1],/Cannot retain/);
assert(!table.has("UMS.ram.I"+k));
ctx.UMSX_FreeRecovery();
assert.equal(table.size,0);
ctx.DataTableSetBank=put;
ctx.UMS47_bankSave(k,removed);
ctx.UMS47_bankSave(k,{name:"",owner:1});
assert.match(errors.at(-1)[1],/Cannot reserve/);
assert.equal(ctx.UMS47_bankRetained(k),removed);
ctx.UMSX_FreeRecovery();
assert.equal(table.size,0);
const setString=ctx.DataTableSetString;
ctx.DataTableSetString=(shared,key,value)=>{
    if(!key.startsWith("UMS.ridx."))setString(shared,key,value);
};
const before=errors.length;
ctx.UMS47_bankSave(k,removed);
assert.equal(errors.length,before+1);
assert.match(errors.at(-1)[1],/Cannot reserve/);
assert.equal(table.size,0);
assert.equal(ctx.uxRecoveryCount,0);
ctx.DataTableSetString=setString;
console.log("PASS abort before replacement on scratch type mismatch, collision or reserve failure");

ctx.UMS47_bankSave(k,removed);
ctx.libA55E0401_gv_ums_backup=false;
ctx.libA55E0401_gv_ums_sec="slot";
ctx.UMS47_bankSave(k,null);
assert.equal(ctx.UMS47_bankLoad(k,removed),null);
ctx.UMSX_FreeRecovery();
assert.equal(table.size,0);
assert.equal(ctx.UMS47_bankRetained(k),null);
console.log("PASS successful load releases the recovery handle without reopening a profile");

// Two handles may share a name and player but carry different pending edits.
// A selected checkpoint may open a fresh bank. Rollback must never do so.
for(const scratchSection of ["UMS12_Recovery","UMS12_Staging"]) {
    const previousErrors=errors.length;
    for(let i=0;i<100;i++) {
        const original={name:"Known",owner:1,pending:i};
        const peer={...original,pending:-1};
        const slot="UMS.ram.bank52."+k;
        data.clear();
        staging.clear();
        ctx.libA55E0401_gv_ums_sec=scratchSection;
        ctx.libA55E0401_gv_ums_backup=true;
        ctx.UMS47_bankSave(k,original);
        ctx.UMS47_bankSave("peer",peer);
        ctx.UMS47_bankSave("empty",null);
        ctx.libA55E0401_gv_ums_backup=false;
        assert.equal(ctx.UMS47_bankRetained(k),original);
        assert.equal(ctx.UMS47_bankRetained("empty"),null);
        assert.equal(ctx.uxRecoveryCount,scratchSection==="UMS12_Recovery"?7:2);
        ctx.libA55E0401_gv_ums_sec="slot";
        ctx.UMS47_bankSave(k,{name:"Known",owner:1});
        const n=opened.length;
        const fresh=ctx.UMS47_bankLoad(k,null);
        assert.equal(opened.length,n+1);
        assert.notEqual(fresh,original);
        assert.equal(ctx.UMS47_bankLoad(k,fresh),fresh);
        assert(ctx.UMS47_bankMatches(k,fresh));
        ctx.libA55E0401_gv_ums_sec=scratchSection;
        ctx.libA55E0401_gv_ums_reverting=true;
        assert.equal(ctx.UMS47_bankLoad(k,fresh),original);
        assert.equal(ctx.UMS47_bankLoad("peer",null),peer);
        assert.equal(ctx.UMS47_bankLoad("empty",fresh),null);
        assert(ctx.UMS47_bankMatches("empty",null));
        assert(ctx.UMS47_bankMatches(k,original));
        assert(!ctx.UMS47_bankMatches(k,peer));
        assert(!ctx.UMS47_bankMatches(k,fresh));
        // No fallback to a live namesake or disk when the pin is gone or stale.
        for(const value of [null,{name:"Known",owner:2},{name:"",owner:1}]) {
            if(value)ctx.DataTableSetBank(true,slot,value);
            else table.delete(slot);
            assert(!ctx.UMS47_bankValid(k,fresh));
            assert.equal(ctx.UMS47_bankLoad(k,fresh),null);
            assert(!ctx.UMS47_bankMatches(k,fresh));
        }
        ctx.DataTableSetBank(true,slot,original);
        ctx.UMS_SaveInt(k,1);
        assert(!ctx.UMS47_bankValid(k,null));
        ctx.libA55E0401_gv_ums_reverting=false;
        assert.equal(opened.length,n+1);
        ctx.UMSX_FreeRecovery();
        assert.equal(ctx.uxRecoveryCount,0);
        assert.equal(table.size,0);
        // A successful checkpoint also releases its unused recovery handle.
        staging.clear();
        ctx.libA55E0401_gv_ums_backup=true;
        ctx.UMS47_bankSave(k,original);
        ctx.libA55E0401_gv_ums_backup=false;
        ctx.libA55E0401_gv_ums_sec="slot";
        ctx.UMS47_bankSave(k,null);
        assert.equal(ctx.UMS47_bankLoad(k,original),null);
        assert.equal(ctx.UMS47_bankRetained(k),original);
        ctx.UMSX_FreeRecovery();
        assert.equal(ctx.UMS47_bankRetained(k),null);
        assert.equal(ctx.uxRecoveryCount,0);
        assert.equal(table.size,0);
    }
    assert.equal(errors.length,previousErrors);
}
console.log("PASS named bank rollback preserves exact handles, with 100 rollbacks and 100 successful cleanups per scratch mode");
