// Execute the Galaxy registry with distinct native actor handles on each rewind.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

let last;
const bag=new Map();
const ctx={
    IntToString:String,StringWord:(s,n)=>s.split(" ")[n-1],
    ActorSend(a,m){if(m.startsWith("Destroy")) a.dead=true; else a.messages.push(m);},
    DataTableSetString(_,k,v){ctx[k]=v;},UnitIsValid:u=>u.valid,
    libNtve_gf_CreateModelAtPoint(model,point){return last={model,point,messages:[]};},
    libNtve_gf_AttachModelToUnit(host,model,attach){return last={host,model,attach,messages:[]};},
    libNtve_gf_ActorLastCreated:()=>last,
    umsv47Top:0,umsv47ReplayTop:0,umsv47Recent:0,umsv47Lost:false
};
for(const [t,d] of [["Int",0],["String",""],["Unit",null],["Point",null]]) {
    ctx["UMS_Save"+t]=(k,v)=>bag.set(t+k,v);
    ctx["UMS_Load"+t]=k=>bag.get(t+k)??d;
}
const aliases=new Map();
Object.assign(ctx,{
    umsv47Keys:[],umsv47KeyValues:[],umsv47KeysUsed:0,c_dataTypeActor:1,
    DataTableSetActor:(shared,k,v)=>{if(shared)aliases.set(k,v);},
    DataTableGetActor:(_,k)=>aliases.get(k),
    DataTableValueExists:(_,k)=>aliases.has(k),
    DataTableValueType:(_,k)=>typeof aliases.get(k)==="number"?2:1,
    DataTableValueRemove:(_,k)=>aliases.delete(k)
});
for(const name of ["ActorOwners","ActorState","ActorTable","ActorTableState"]) {
    const src=fs.readFileSync("ums_scenario/galaxy/"+name+".galaxy","utf8");
    for(const [,cols,id] of src.matchAll(/^\w+\[2049\](\[17\])? (\w+);/gm)) {
        ctx[id]=Array.from({length:2049},()=>cols?[]:null);
    }
    for(const [code] of src.matchAll(/^\w+ UMSV47_\w+\([^\n]*\) \{[^]*?^\}/gm)){
        vm.runInNewContext(code.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,p)=>"function "+n+"("+p.replace(/\w+ (\w+)/g,"$1")+")")
            .replace(/^(\s*)(doodad|actor|string|unit|int|point|bool) /gm,"$1let "),ctx);
    }
}
const a=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",{x:1,y:2});
const b=ctx.UMSV47_libNtve_gf_AttachModelToUnit({valid:true},"nest","origin");
ctx.UMSV47_ActorSend(a,"SetScale 1");
ctx.UMSV47_ActorSend(a,"SetScale 2");
ctx.UMSV47_ActorSend(a,"TextureSelectById blue");
ctx.UMSV47_ActorSend(a,"TextureSelectById green");
ctx.UMSV47_ActorSend(a,"AnimPlay Stand Death");
ctx.UMSV47_ActorSend(a,"AnimSetPaused Stand");
ctx.UMSV47_ActorSend(b,"SetHeight 3");
ctx.UMSV47_ActorSend(b,"AnimSetTimeScaleGlobal 1");
ctx.UMSV47_ActorSend(b,"AnimSetTimeScaleGlobal 0.75");
Object.assign(ctx,{
    DoodadFromId:id=>({id}),ActorFromDoodad:site=>site,
    libNtve_gf_AttachModelToActor:(host,model,attach)=>({host,model,attach,messages:[]})
});
const mount=ctx.UMSV47_libNtve_gf_AttachModelToActor(123,"test","origin");
ctx.UMSV47_ActorSend(mount,"SetTeamColor 0,0,255 0,0,255");
const placed={id:887,messages:[]};
ctx.DoodadFromId=id=>id===887?placed:{id};
assert.equal(ctx.UMSV47_ActorFromDoodad(887),placed);
assert.equal(ctx.UMSV47_ActorFromDoodad(887),placed);
ctx.UMSV47_DataTableSetActor(true,"first",a);
ctx.UMSV47_DataTableSetActor(true,"second",a);
ctx.UMSV47_DataTableSetActor(false,"local",b);
ctx.UMSV47_Begin(true);
ctx.UMSV47_TableIO(true);
ctx.UMSV47_Save("placed",placed);
ctx.UMSV47_Save("reference",placed);
ctx.UMSV47_Save("mount",mount);
ctx.UMSV47_Save("a",a);
ctx.UMSV47_Save("alias",a);
ctx.UMSV47_Save("b",b);
ctx.UMSV47_ActorSend(a,"Destroy Immediate");
for(let n=0;n<100;n++){
    const extra=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("future",{x:0,y:0});
    ctx.UMSV47_DataTableSetActor(true,"future",extra);
    ctx.UMSV47_DataTableSetActor(true,"reused",extra);
    aliases.set("reused",7);
    ctx.UMSV47_DataTableSetActor(true,"reassigned",extra);
    aliases.set("reassigned",placed);
    ctx.UMSV47_Begin(false);
    ctx.UMSV47_TableIO(false);
    assert.equal(aliases.has("future"),false);
    assert.equal(aliases.has("local"),false);
    assert.equal(aliases.get("reused"),7);
    assert.equal(aliases.get("reassigned"),placed);
    assert.equal(aliases.get("first"),aliases.get("second"));
    assert(extra.dead);
    const child=ctx.UMSV47_Load("b");
    const parent=ctx.UMSV47_Load("alias");
    assert.equal(parent,ctx.UMSV47_Load("a"));
    assert.equal(aliases.get("first"),parent);
    assert.notEqual(parent,a);
    assert.equal(ctx["UMS.VerifyError"],undefined);
    assert.deepEqual(parent.messages,["SetScale 2","TextureSelectById green","AnimPlay Stand Death","AnimSetPaused Stand"]);
    assert.deepEqual(child.messages,["SetHeight 3","AnimSetTimeScaleGlobal 0.75"]);
    assert.equal(child.host.valid,true);
    const mounted=ctx.UMSV47_Load("mount");
    assert.equal(mounted.host.id,123);
    assert.deepEqual(mounted.messages,["SetTeamColor 0,0,255 0,0,255"]);
    assert.equal(ctx.UMSV47_Load("placed"),placed);
    assert.equal(ctx.UMSV47_Load("reference"),placed);
    assert(!placed.dead);
    assert.equal(ctx.umsv47Top,4);
    assert.equal(ctx.UMSV47_Load("empty"),null);
}
assert.equal(ctx["UMS.Block"],undefined);
for(let i=0;i<2200;i++){
    const name="replace"+i;
    ctx.UMSV47_DataTableSetActor(true,name,placed);
    aliases.delete(name);
}
assert.equal(ctx.umsv47Lost,false);
assert.equal(aliases.get("first"),aliases.get("second"));
console.log("PASS actor table x100, typed aliases, reassignment, 2200 transient keys without overflow");
bag.set("Intbroken",2049);
assert.equal(ctx.UMSV47_Load("broken"),null);
assert.match(ctx["UMS.Block"],/Invalid actor slot/);
console.log("PASS visual actors x100 with reverse creation order, future cleanup, aliases, last property, host and invalid slot");


// Exercise the emitted batch IO, with different zone sizes and a partial last zone.
const batch=fs.readFileSync("ums_scenario/galaxy/ActorBatches.galaxy","utf8")
  .replaceAll("@zones","3").replaceAll("@width","9000").replaceAll("@name","trees")
  .replaceAll("@field","grid").replaceAll("@count","used")
  .replace("@size","    if (recipe==1) { return 64; }\n    if (recipe==2) { return 40; }")
  .replace("@create","    grow(recipe);");
let zone=0;
const sim={...ctx,grid:[[],[],[]],used:[0,0,0],treesLive:[0,0,0],treesRecipe:[[],[],[]],Wait(){},c_timeReal:1,
    grow(id){
        const n=sim.used[zone];
        sim.treesRecipe[zone][n]=id;
        for(let i=0;i<(id===1?64:40);i++) sim.grid[zone][sim.used[zone]++]={id};
    }};
for(const [code] of batch.matchAll(/^\w+ trees\w+\([^\n]*\) \{[^]*?^\}/gm)){
    vm.runInNewContext(code.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,p)=>"function "+n+"("+p.replace(/\w+ (\w+)/g,"$1")+")")
        .replace(/^(\s*)(string|int|bool) /gm,"$1let "),sim);
}
for(let i=0;i<140;i++)sim.grow(1);
sim.grow(2);
assert.equal(sim.used[0],9000);
sim.treesIO(true);
for(let cut=0;cut<100;cut++){
    zone=1;sim.grow(2);
    const old=sim.grid[0][8999],future=sim.grid[1][39];
    sim.treesPrepare();
    sim.used=[9000,0,0];
    zone=0;sim.treesIO(false);
    assert.deepEqual(sim.used,[9000,0,0]);
    assert(old.dead && future.dead);
    assert.equal(sim.grid[0][8999].id,2);
    assert.equal(sim.grid[1][39],null);
}
console.log("PASS 9000 decorative actors x100, future zone removed, order and tail restored");


const phase=fs.readFileSync("ums_scenario/galaxy/PrivatePhase.galaxy","utf8")
  .replaceAll("@id","cfg").replaceAll("@var","provider");
function session() {
    const s={...ctx,cfgBase:"base",provider:"base",cfgKnown:false,cfgActive:""};
    delete s["UMS.Block"];
    s.DataTableSetString=(_,k,v)=>s[k]=v;
    for(const [code] of phase.matchAll(/^\w+ cfg\w+\([^\n]*\) \{[^]*?^\}/gm)){
        vm.runInNewContext(code.replace(/^\w+ (\w+)\(([^)]*)\)/,(_,n,p)=>"function "+n+"("+p.replace(/\w+ (\w+)/g,"$1")+")")
            .replace(/^(\s*)int /gm,"$1let "),s);
    }
    return s;
}
bag.clear();
const phase1=session();
phase1.cfgIO(true);
phase1.provider="ready";
assert(phase1.cfgCheck(false,true));
phase1.cfgIO(false);
assert.equal(phase1.provider,"base");
phase1.provider="ready";
phase1.cfgIO(true);
assert.deepEqual([...bag],[["Intcfg",2]]);
const phase2=session();
assert(!phase2.cfgCheck(false,true));
phase2.provider="another session";
assert(phase2.cfgCheck(false,true));
phase2.provider="base";
phase2.cfgIO(false);
assert.equal(phase2.provider,"another session");
phase2.provider="third state";
phase2.cfgIO(true);
assert.match(phase2["UMS.Block"],/Unknown private/);
console.log("PASS local provider phase only, fresh session, incomplete setup and unexpected values");

// Exhaust the complete opcode set including both SDK spellings.
const ownerSource=fs.readFileSync("ums_scenario/galaxy/ActorOwners.galaxy","utf8");
const supported=[...ownerSource.matchAll(/op!="(\w+)"/g)].map(m=>m[1]);
const width=Number(ownerSource.match(/\[2049\]\[(\d+)\] umsv47Message/)[1]);
assert.equal(new Set(supported).size,width);
const saturated=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",{x:1,y:2});
for(const value of [1,2]) for(const op of supported) ctx.UMSV47_ActorSend(saturated,op+" "+value);
const row=ctx.umsv47Live.indexOf(saturated);
assert.ok(row>0);
assert.equal(ctx.umsv47Length[row],width);
assert.deepEqual(ctx.umsv47Message[row],supported.map(op=>op+" 2"));
console.log("PASS full actor message inventory fits allocated row and updates in place");
