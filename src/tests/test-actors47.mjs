// Execute the Galaxy registry with distinct native actor handles on each rewind.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

let last;
const bag=new Map();
const ctx={
    Point:(x,y)=>({x,y}),PointSetHeight:(p,h)=>{p.height=h;},PointSetFacing:(p,a)=>{p.facing=a;},
    PointGetX:p=>p.x,PointGetY:p=>p.y,PointGetHeight:p=>p.height??0,PointGetFacing:p=>p.facing??0,
    c_animNameDefault:"Default", c_animTimeDefault:-1, c_animFlagPlayForever:1,
    IntToString:String,StringWord:(s,n)=>s.split(" ")[n-1]??"",
    StringLength:s=>s.length,StringSub:(s,a,b)=>s.slice(a-1,b),
    StringToInt:s=>parseInt(s,10)||0,StringFind:(s,v)=>s.indexOf(v)+1,
    ActorSend(a,m){if(m.startsWith("Destroy")) a.dead=true; else a.messages.push(m);},
    DataTableSetString(_,k,v){ctx[k]=v;},UnitIsValid:u=>u.valid,
    libNtve_gf_CreateModelAtPoint(model,point){return last={model,point,messages:[]};},
    libNtve_gf_AttachModelToUnit(host,model,attach){return last={host,model,attach,messages:[]};},
    libNtve_gf_ActorLastCreated:()=>last,
    umsv47Top:0,umsv47ReplayTop:0,umsv47Recent:0,umsv47Lost:false
};
for(const [t,d] of [["Real",0],["Int",0],["String",""],["Unit",null],["Point",null]]) {
    ctx["UMS_Save"+t]=(k,v)=>bag.set(t+k,v);
    ctx["UMS_Load"+t]=k=>bag.get(t+k)??d;
}
ctx.libA55E0401_gf_GuiGet=key=>{
    const type={I:"Int",F:"Real",S:"String",P:"Point",R:"Unit"}[key[0]];
    const value=bag.get(type+key.slice(1));
    if(value==null) return "";
    if(type==="Unit" && typeof value==="object") return "1";
    if(type==="Point" && typeof value==="object") return [value.x,value.y,0,0].join(" ");
    return String(value);
};
const aliases=new Map();
Object.assign(ctx,{
    umsv47Keys:[],umsv47KeyValues:[],umsv47KeysUsed:0,c_dataTypeActor:1,
    DataTableSetActor:(shared,k,v)=>{if(shared)aliases.set(k,v);},
    DataTableGetActor:(_,k)=>aliases.get(k),
    DataTableValueExists:(_,k)=>aliases.has(k),
    DataTableValueType:(_,k)=>typeof aliases.get(k)==="number"?2:1,
    DataTableValueRemove:(_,k)=>aliases.delete(k)
});
for(const name of ["ActorOwners","BankNumbers50","ActorState","ActorTable","ActorTableState"]) {
    const src=fs.readFileSync("ums_scenario/galaxy/"+name+".galaxy","utf8").replaceAll("@prefix","UMSV47_");
    for(const [,cols,id] of src.matchAll(/^\w+\[2049\](\[\d+\])? (\w+);/gm)) {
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
ctx.UMSV47_Save("empty",null);
ctx.UMSV47_ActorSend(a,"Destroy Immediate");
ctx.UMSV47_Save("retired",a);
assert.equal(bag.get("Intretired"),-1);
assert.equal(bag.get("Intempty"),0);
assert.match(ctx["UMS.FieldReport"],/Retired or unknown/);
assert(ctx.UMSV47_TableRecord());
for(const name of ["placed","reference","mount","a","alias","b","empty","retired"]) {
    assert(ctx.UMSV47_Record(name),name);
}
assert(!ctx.UMSV47_Record("lost"));
assert(!ctx.UMSV47_Matches("lost",null));
const aRecipe="Visual47_"+bag.get("Inta");
const bRecipe="Visual47_"+bag.get("Intb");
function corrupt(key,value,test) {
    assert(bag.has(key),key);
    const before=bag.get(key);
    if(value===undefined) bag.delete(key);
    else bag.set(key,value);
    try { test(); } finally { bag.set(key,before); }
}
for(const [key,value] of [
    ["Inta",undefined],["Inta",-2],["Inta",2049],["Int"+aRecipe,0],
    ["Int"+aRecipe+"Count",undefined],["Int"+aRecipe+"Count",29],
    ["String"+aRecipe,""],["Point"+aRecipe,undefined],["Point"+aRecipe,"1 2 3 nope"],
    ["String"+aRecipe+"Msg0","Destroy Immediate"],["String"+aRecipe+"Msg0","AnimPlay other"],
    ["String"+aRecipe+"Msg1",undefined]
]) corrupt(key,value,()=>assert(!ctx.UMSV47_Record("a"),key));
corrupt("Unit"+bRecipe,"-1",()=>assert(!ctx.UMSV47_Record("b")));
corrupt("Unit"+bRecipe,"12junk",()=>assert(!ctx.UMSV47_Record("b")));
corrupt("IntTableActor47_1",undefined,()=>assert(!ctx.UMSV47_TableRecord()));
corrupt("IntVisual47_"+bag.get("Intplaced")+"Site",0,()=>assert(!ctx.UMSV47_Record("placed")));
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
    assert(ctx.UMSV47_Matches("a",parent));
    assert(ctx.UMSV47_Matches("alias",parent));
    assert(!ctx.UMSV47_Matches("alias",child));
    assert(ctx.UMSV47_Matches("b",child));
    assert(ctx.UMSV47_Matches("empty",null));
    assert.equal(ctx.UMSV47_Load("retired"),null);
    assert(ctx.UMSV47_Matches("retired",null));
    assert(!ctx.UMSV47_Matches("retired",parent));
    assert.equal(aliases.get("first"),parent);
    assert.notEqual(parent,a);
    assert.equal(ctx["UMS.VerifyError"],undefined);
    assert.deepEqual(parent.messages,["SetScale 2","TextureSelectById green","AnimPlay Stand Death","AnimSetPaused Stand"]);
    assert.deepEqual(child.messages,["SetHeight 3","AnimSetTimeScaleGlobal 0.75"]);
    assert.equal(child.host.valid,true);
    const mounted=ctx.UMSV47_Load("mount");
    assert(ctx.UMSV47_Matches("mount",mounted));
    assert.equal(mounted.host.id,123);
    assert.deepEqual(mounted.messages,["SetTeamColor 0,0,255 0,0,255"]);
    assert.equal(ctx.UMSV47_Load("placed"),placed);
    assert.equal(ctx.UMSV47_Load("reference"),placed);
    assert(ctx.UMSV47_Matches("placed",placed));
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
assert.equal(phase2.cfgCheck(false,true),false);
phase2.cfgIO(false);
assert.equal(phase2.provider,"third state");
bag.clear();
phase2.cfgIO(true);
assert.equal(bag.size,0);
assert.match(phase2["UMS.Block"],/Unknown private/);
console.log("PASS local provider phase only, fresh session, incomplete setup and unexpected values");

// Exhaust the complete opcode set including both SDK spellings.
const ownerSource=fs.readFileSync("ums_scenario/galaxy/ActorOwners.galaxy","utf8");
const supported=[...ownerSource.matchAll(/op=="(\w+)"\) \{ return \d+;/g)].map(m=>m[1]);
const width=Number(ownerSource.match(/\[2049\]\[(\d+)\] umsv47Message/)[1]);
assert.equal(new Set(supported).size+2,width);
assert.deepEqual([...supported,"@Face","@Loop"].map(ctx.UMSV47_RecipeProperty),Array.from({length:width},(_,i)=>i));
const saturated=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",{x:1,y:2});
for(const value of [1,2]) for(const op of supported) ctx.UMSV47_ActorSend(saturated,op+" "+value);
const row=ctx.umsv47Live.indexOf(saturated);
assert.ok(row>0);
assert.equal(ctx.umsv47Length[row],width-2);
assert.deepEqual(ctx.umsv47Message[row],supported.map(op=>op+" 2"));
Object.assign(ctx,{
    libNtve_gf_PlayAnimation(a,name,props,flags,duration){a.messages.push(["loop",name,props,flags,duration]);},
    libNtve_gf_ClearAnimation(a,name){a.messages.push(["clear",name]);},
    libNtve_gf_MakeModelFaceAngle(a,angle){a.messages.push(["angle",angle]);}
});
const play=(v,props,flags=1)=>ctx.UMSV47_libNtve_gf_PlayAnimation(v,"Default",props,flags,-1);
const face=(v,angle)=>ctx.UMSV47_libNtve_gf_MakeModelFaceAngle(v,angle);
face(saturated,90.25);
play(saturated,"Stand Work Start");
assert.equal(ctx.umsv47Length[row],width);
console.log("PASS full actor message inventory fits allocated row and updates in place");

bag.clear();
delete ctx["UMS.Block"];
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("full",saturated);
assert(ctx.UMSV47_Record("full"));
const fx=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",{x:1,y:2});
for(const msg of ["SetZ 2","SetFacing 90","ModelSwap m 2","SetZ 6","SetCastShadows 0"]) {
    ctx.UMSV47_ActorSend(fx,msg);
}
ctx.UMSV47_Save("fx",fx);
ctx.UMSV47_Save("site",placed);
ctx.UMSV47_Begin(false);
const restored=ctx.UMSV47_Load("fx");
assert.deepEqual(restored.messages,["SetFacing 90","ModelSwap m 2","SetZ 6","SetCastShadows 0"]);
assert(ctx.UMSV47_Matches("fx",restored));
assert(ctx.UMSV47_Matches("full",ctx.UMSV47_Load("full")));
ctx.UMSV47_ActorSend(restored,"SetZ 7");
assert(!ctx.UMSV47_Matches("fx",restored));
ctx.UMSV47_ActorSend(restored,"Destroy Immediate");
assert.equal(ctx.UMSV47_Find(restored),0);
assert(!ctx.UMSV47_Matches("fx",restored));
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("fx",null);
assert.equal(ctx.UMSV47_Load("fx"),null);
assert(ctx.UMSV47_Matches("fx",null));
assert.equal(ctx["UMS.VerifyError"],undefined);
assert.equal(ctx.UMSV47_Load("site"),placed);
bag.set("Intduplicate",2048);
bag.set("IntVisual47_2048",7);
bag.set("IntVisual47_2048Site",887);
bag.set("IntVisual47_2048Count",0);
assert.equal(ctx.UMSV47_Load("duplicate"),null);
assert.match(ctx["UMS.VerifyError"],/reused actor/);
assert(!placed.dead);
console.log("PASS actor bank preflight, explicit null and retirement, identity, command order and duplicate placement");

ctx.UMSV47_Begin(true);
const missingPoint=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",null);
ctx.UMSV47_Save("invalid",missingPoint);
assert.match(ctx["UMS.Block"],/Incomplete actor recipe invalid/);
delete ctx["UMS.Block"];
delete ctx["UMS.VerifyError"];
ctx.UMSV47_Begin(false);
const savedConstructor=ctx.libNtve_gf_CreateModelAtPoint;
ctx.libNtve_gf_CreateModelAtPoint=()=>null;
assert.equal(ctx.UMSV47_Load("full"),null);
assert(!ctx.UMSV47_Matches("full",null));
assert.match(ctx["UMS.VerifyError"],/Missing or reused actor/);
ctx.libNtve_gf_CreateModelAtPoint=savedConstructor;
console.log("PASS incomplete capture blocked and lost live actor reported for rollback");

delete ctx["UMS.VerifyError"];
ctx.UMSV47_Begin(false);
const first=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("old",{x:1,y:2});
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("firstGeneration",first);
ctx.UMSV47_ActorSend(first,"Destroy Immediate");
const next=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("new",{x:3,y:4});
assert.equal(ctx.UMSV47_Find(next),bag.get("IntfirstGeneration"));
ctx.UMSV47_Save("secondGeneration",next);
assert.match(ctx["UMS.Block"],/Reused actor slot during capture/);
assert(!bag.has("IntsecondGeneration"));
delete ctx["UMS.Block"];
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("secondGeneration",next);
assert(ctx.UMSV47_Record("secondGeneration"));
assert.equal(ctx["UMS.Block"],undefined);
assert.equal(bag.get("StringVisual47_"+bag.get("IntsecondGeneration")),"new");
console.log("PASS slot reuse blocked within one capture and permitted in a new checkpoint");

bag.clear();
ctx.UMSV47_Begin(false);
const origin={x:1,y:2,height:4,facing:45};
const live=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",origin);
origin.height=11;
origin.facing=100;
face(live,5);
play(live,"Start");
ctx.UMSV47_ActorSend(live,"ModelSwap m 2");
play(live,"Stand Work Start");
ctx.UMSV47_ActorSend(live,"AnimSetTimeScale BSD 0.250000");
face(live,-122.125);
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("loop",live);
ctx.UMSV47_Save("copy",live);
const loopKey="Visual47_"+bag.get("Intloop");
for(const [key,value] of [
    ["Real"+loopKey+"Face",undefined],["Real"+loopKey+"Face","10junk"],
    ["String"+loopKey+"Loop",""],["String"+loopKey+"Loop",undefined],
    ["String"+loopKey+"Msg0","@Loop"],["String"+loopKey+"Msg1","@Face"],
    ["String"+loopKey+"Msg3","@Face 45"],["String"+loopKey+"Msg3","AnimBracketStop"],
    ["String"+loopKey+"Msg3","AnimPlay Default Dance"]
]) corrupt(key,value,()=>assert(!ctx.UMSV47_Record("loop"),key));
for(let turn=0;turn<100;turn++){
    ctx.UMSV47_Begin(false);
    const copy=ctx.UMSV47_Load("copy");
    assert.equal(copy,ctx.UMSV47_Load("loop"));
    assert.deepEqual(copy.point,{x:1,y:2,height:4,facing:45});
    assert.deepEqual(copy.messages,["ModelSwap m 2",["loop","Default","Stand Work Start",1,-1],
        "AnimSetTimeScale BSD 0.250000",["angle",-122.125]]);
    assert(ctx.UMSV47_Matches("loop",copy));
    corrupt("Point"+loopKey,{x:1,y:2,height:4,facing:90},()=>assert(!ctx.UMSV47_Matches("loop",copy)));
    corrupt("Real"+loopKey+"Face",3,()=>assert(!ctx.UMSV47_Matches("loop",copy)));
    corrupt("String"+loopKey+"Loop","Other",()=>assert(!ctx.UMSV47_Matches("loop",copy)));
}
for(const cancel of [
    a=>play(a,"Death",0),
    a=>ctx.UMSV47_libNtve_gf_ClearAnimation(a,"Default"),
    a=>ctx.UMSV47_ActorSend(a,"AnimClearAll"),
    a=>ctx.UMSV47_ActorSend(a,"AnimPlay Default Dance")
]){
    ctx.UMSV47_Begin(false);
    const copy=ctx.UMSV47_Load("copy");
    cancel(copy);
    ctx.UMSV47_ActorSend(copy,"@Loop");
    ctx.UMSV47_Begin(true);
    ctx.UMSV47_Save("cancelled",copy);
    ctx.UMSV47_Begin(false);
    const stopped=ctx.UMSV47_Load("cancelled");
    assert(!stopped.messages.some(m=>m[0]==="loop" || m==="@Loop"));
    assert(ctx.UMSV47_Matches("cancelled",stopped));
    // Keep the original loop fixture in the bank for the next run.
    play(stopped,"Stand Work Start");
    ctx.UMSV47_Begin(true);
    ctx.UMSV47_Save("copy",stopped);
}
console.log("PASS typed actor actions x100, payload and order, alias, clear and one-shot cancellation");

ctx.UMSV47_Begin(false);
const aliasA=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",{x:0,y:0});
const aliasB=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",{x:1,y:1});
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("left",aliasA);
ctx.UMSV47_Save("right",aliasB);
face(aliasA,1);
ctx.UMSV47_Save("changedAlias",aliasA);
assert.match(ctx["UMS.Block"],/during capture/);
delete ctx["UMS.Block"];
ctx.UMSV47_Begin(false);
const firstLive=ctx.UMSV47_Load("left");
ctx.libNtve_gf_CreateModelAtPoint=()=>firstLive;
assert.equal(ctx.UMSV47_Load("right"),null);
assert.match(ctx["UMS.VerifyError"],/reused actor/);
ctx.libNtve_gf_CreateModelAtPoint=savedConstructor;
assert.equal(ctx.umsv47Top,1);
console.log("PASS repeated constructor result blocked and changed alias rejected");

delete ctx["UMS.VerifyError"];
ctx.UMSV47_Begin(false);
const marker=ctx.UMSV47_libNtve_gf_CreateModelAtPoint("m",{x:1,y:2});
const end="AnimBracketStop BSD 0 0.250000";
const start="AnimBracketStart BSD Birth Stand Death OpeningPlayForever";
const clear="ClearOpacity 0.000000 GateOff";
play(marker,"Stand");
ctx.UMSV47_ActorSend(marker,"AnimPlay Other Dance");
ctx.UMSV47_ActorSend(marker,end);
ctx.UMSV47_ActorSend(marker,clear);
ctx.UMSV47_ActorSend(marker,start);
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("marker",marker);
ctx.UMSV47_Begin(false);
const reopened=ctx.UMSV47_Load("marker");
assert.deepEqual(reopened.messages,[["loop","Default","Stand",1,-1],"AnimPlay Other Dance",clear,start]);
ctx.UMSV47_ActorSend(reopened,end);
ctx.UMSV47_Begin(true);
ctx.UMSV47_Save("marker",reopened);
ctx.UMSV47_Begin(false);
const closed=ctx.UMSV47_Load("marker");
assert.deepEqual(closed.messages,[["loop","Default","Stand",1,-1],"AnimPlay Other Dance",clear,start,end]);
assert(ctx.UMSV47_Matches("marker",closed));
const closedKey="Visual47_"+bag.get("Intmarker");
corrupt("String"+closedKey+"Msg2",end,()=>corrupt("String"+closedKey+"Msg4",clear,()=>assert(!ctx.UMSV47_Record("marker"))));
assert.equal(ctx["UMS.VerifyError"],undefined);
console.log("PASS bracket stop restored after start, reopened bracket drops obsolete stop, independent names preserved");
