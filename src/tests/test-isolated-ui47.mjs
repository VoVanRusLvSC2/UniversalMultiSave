// Exercise the actual isolated dialog adapter, including its lifetime gate.
import fs from "node:fs";
import assert from "node:assert/strict";
import vm from "node:vm";

const bridge=fs.readFileSync("mod/tracked/DialogControls.galaxy","utf8")
    .match(/int UMSX_OverlayIndex\([^]*?bool UMSX_WindowVisibility\([^]*?^\}/m)[0]
    .replace(/libA55E0401_gv_/g,"").replaceAll("libA55E0401_gf_GuiHuman","ums_human")
    .replaceAll("libA55E0401_gf_GuiOverlaySeat","ums_overlaySeat")
    .replace(/^(?:int|bool) UMSX_/gm,"function UMSX_");
const code=(bridge+"\n"+["IsolatedUI","ExternalWidget"].map(file=>
    fs.readFileSync("ums_scenario/galaxy/"+file+".galaxy","utf8")
).join("\n")).replace(/^(?:void |bool (?=UMSL47_DialogSurface|UMSL51_ExternalRecord))/gm,"function ")
 .replace(/\b(?:string|bool|int) (?=\w+[,)]|\w+,bool)/g,"")
 .replace(/^(\s*)(?:int|bool|string) /gm,"$1let ");
const bank=new Map(),table=new Map();
let priority=0, denyOrder=false;
let active=true, enabled=false, image=false, denied=false, controls=0, reads=0;
function check(id){assert.equal(id,12);assert(active);reads++;}
let channel=0,offscreen=false,modal=false,rejectSurface=false;
const env={
    libA55E0401_gf_GuiGet:k=>{
        const key=k.substring(1);
        if (!bank.has(key)) return "";
        return String(k[0]==="B" ? Number(bank.get(key)) : bank.get(key));
    },
    ums_overlayCount:0,
    DialogGetChannel:()=>channel,DialogSetChannel:(_,v)=>{if(!rejectSurface)channel=v},
    DialogIsOffscreen:()=>offscreen,DialogSetOffscreen:(_,v)=>{if(!rejectSurface)offscreen=v},
    DialogIsModal:()=>modal,
    StringWord:(s,n)=>s.split(" ")[n-1]??"",
    UMSX_DialogMountIO(){},
    UMS_SaveInt:(k,v)=>bank.set(k,v),UMS_LoadInt:k=>bank.get(k)??0,
    UMS_SaveBool:(k,v)=>bank.set(k,v),UMS_LoadBool:k=>bank.get(k)??false,
    DataTableSetString:(_,k,v)=>table.set(k,v),DataTableValueExists:(_,k)=>table.has(k),
    IntToString:String,StringToInt:Number,
    DialogGetRenderPriority:id=>{check(id);return priority},
    DialogSetRenderPriority:(id,v)=>{check(id);if(!denyOrder)priority=v},
    DialogIsEnabled:id=>{check(id);return enabled},
    DialogIsImageVisible:id=>{check(id);return image},
    DialogSetEnabled:(id,value)=>{check(id);if(!denied)enabled=value},
    DialogSetImageVisible:(id,value)=>{check(id);image=value},
    UMSX_Control:()=>{controls++},c_maxPlayers:3,c_playerTypeUser:1,c_playerStatusActive:1,
    PlayerType:()=>1,PlayerStatus:()=>1,UMS_GetMappedPlayer:p=>3-p,
    PlayerGroupSingle:p=>p,DialogIsVisible:(id,p)=>{check(id);return shown[p]},
    DialogSetVisible:(id,p,v)=>{check(id);shown[p]=v},IntToString:String
};
let shown=[false,true,false];
let surface={full:false,w:256,h:64,a:2,x:-5,y:0,parent:0,title:"",img:"",alpha:0};
for (const kind of ["String","Real","Text"]) {
    env["UMS_Save"+kind]=(key,v)=>bank.set(key,v);
    env["UMS_Load"+kind]=key=>bank.get(key)??(kind==="Real"?0:"");
}
for (const [field,prop] of Object.entries({Title:"title",Image:"img",Transparency:"alpha",Width:"w",Height:"h",Anchor:"a",OffsetX:"x",OffsetY:"y",RelativeDialog:"parent"})){
    env["DialogGet"+field]=id=>{check(id);return surface[prop]};
    env["DialogSet"+field]=(id,v)=>{check(id);surface[prop]=v};
}
env.DialogIsFullscreen=id=>{check(id);return surface.full};
env.DialogSetFullscreen=(id,v)=>{check(id);surface.full=v};
env.DialogSetSize=(id,w,h)=>Object.assign(surface,{w,h});
env.DialogSetPosition=(id,a,x,y)=>Object.assign(surface,{a,x,y,parent:0});
vm.runInNewContext(code+"\numsl47DialogEpoch=0; umsl47DialogCollect=false;",env);
assert.equal(env.UMSL51_ExternalRecord("ext",false),false);
bank.set("extUILive",false);
assert.equal(env.UMSL51_ExternalRecord("ext",false),true);
env.UMSL47_ExternalWidget("ext",12,false,false);
assert.match(table.get("UMS.FieldReport"),/created after checkpoint/);
table.clear();
bank.set("extUILive",true);
assert.equal(env.UMSL51_ExternalRecord("ext",false),true);
bank.set("extSeats47",3);
assert.equal(env.UMSL51_ExternalRecord("ext",false),false);
bank.set("extshow1",false);
assert.equal(env.UMSL51_ExternalRecord("ext",false),true);
bank.set("extshow1",2);
assert.equal(env.UMSL51_ExternalRecord("ext",false),false);
bank.set("extSeats48",0);
assert.equal(env.UMSL51_ExternalRecord("ext",true),false);
bank.set("extSeats48",1);
assert.equal(env.UMSL51_ExternalRecord("ext",true),true);
bank.clear();
for (const invoke of [
    save=>env.UMSL_Widget("A",12,4,false,save),
    save=>env.UMSL47_ExternalWidget("A",12,false,save)
]){
    for(let i=0;i<100;i++){
        enabled=Boolean(i&1);image=Boolean(i&2);
        surface={...surface,title:i%2?"named":"",alpha:(i%4)/4,img:i%2?"A.dds":""};
        const original={...surface};
        const initialOrder=priority=[0,550,600,100][i%4];
        shown=[false,true,false];
        invoke(true);
        Object.assign(surface,{full:true,title:"later",img:"later",alpha:1,w:999,h:200,x:34,y:9,a:5,parent:20});
        assert.equal(bank.get("AUID47"),1+2*(i&3));
        enabled=!enabled;image=!image;priority=33;
        invoke(false);
        assert.deepEqual([enabled,image],[Boolean(i&1),Boolean(i&2)]);
        assert.deepEqual(surface,original);
        assert.deepEqual(shown,[false,false,true]);
        assert.equal(priority,initialOrder);
        assert.equal(table.size,0);
    }
    denyOrder=true;priority=10;
    invoke(false);
    assert.match(table.get("UMS.FieldReport"),/priority mismatch/);
    table.clear();denyOrder=false;
    bank.delete("AsurfOrder");
    invoke(false);
    assert.equal(priority,10);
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
{
    const original={...env};
    env.PlayerStatus=p=>p===1?1:0;
    shown=[false,true,false];
    env.UMSL47_ExternalWidget("Solo",12,false,true);
    env.PlayerStatus=()=>1;
    // A formerly absent participant now has a live dialog, preserve it.
    shown=[false,false,true];
    env.UMS_GetMappedPlayer=p=>p;
    env.UMSL47_ExternalWidget("Solo",12,false,false);
    assert.deepEqual(shown,[false,true,true]);
    // Adversarial duplicate mapping, independently of the bank seat checks.
    shown[2]=false;
    env.UMS_GetMappedPlayer=()=>2;
    env.UMSL47_ExternalWidget("Solo",12,false,false);
    assert.equal(shown[2],true,"empty seat overwrote remapped visibility");
    shown[2]=false;
    env.DialogSetVisible=()=>{};
    env.UMSL47_ExternalWidget("Solo",12,false,false);
    assert.match(table.get("UMS.FieldReport"),/visibility mismatch Solo P2/);
    table.clear();
    Object.assign(env,original);
    // Snapshots without seat masks retain their original per-player booleans.
    bank.delete("SoloSeats47");
    bank.set("Soloshow2",false);
    env.UMSL47_ExternalWidget("Solo",12,false,false);
    assert.deepEqual(shown,[false,false,true]);
    env.PlayerStatus=()=>0;
    env.UMSL47_ExternalWidget("None",12,false,true);
    assert.equal(bank.get("NoneSeats47"),1);
    Object.assign(env,original);
    env.UMSL47_ExternalWidget("None",12,false,false);
    assert.deepEqual(shown,[false,false,true]);
}
console.log("PASS dialog visibility skips absent seats, reports rejected writes and reads legacy snapshots");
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
    libA55E0401_gf_GuiGet:k=>{
        const key=k.substring(1);
        if (!bank.has(key)) return "";
        return String(k[0]==="B" ? Number(bank.get(key)) : bank.get(key));
    },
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
for (const invoke of [
    save=>env.ums_panelIO(12,"routing",save),
    save=>env.UMSL47_DialogSurface("routing",12,save)
]){
    for (let i=0;i<100;i++){
        const expected=[i%4,!!(i&1)];
        [channel,offscreen]=expected;
        modal=!!(i&2);
        invoke(true);
        channel=9;offscreen=!offscreen;
        invoke(false);
        assert.deepEqual([channel,offscreen],expected);
    }
    table.clear();modal=!modal;channel=8;
    invoke(false);
    assert.match(table.get("UMS.VerifyError"),/modal/i);
    assert.equal(channel,8);
    table.clear();modal=!modal;rejectSurface=true;
    invoke(false);
    assert.match(table.get("UMS.VerifyError"),/channel/i);
    rejectSurface=false;table.clear();invoke(false);
    assert.equal(channel,3);
}
bank.set("routingChannel","3");
env.UMSL47_DialogSurface("routing",12,false);
assert.match(table.get("UMS.VerifyError"),/Invalid dialog routing/);
table.clear();bank.delete("routingChannel");
memory.set("routing",memory.get("routing").split(" ").slice(0,11).join(" "));
modal=false;channel=9;offscreen=true;
env.UMSL47_DialogSurface("routing",12,false);
env.ums_panelIO(12,"routing",false);
assert.deepEqual([channel,offscreen],[9,true]);
assert(!table.has("UMS.VerifyError"));
channel=0;offscreen=false;env.ums_unverified=0;
env.UMSL_Widget("guard",12,4,false,true);
modal=true;enabled=!enabled;image=!image;shown=[false,true,false];
const beforeRouting=[enabled,image,...shown];
env.UMSL_Widget("guard",12,4,false,false);
assert.match(table.get("UMS.VerifyError"),/modal/i);
assert.deepEqual([enabled,image,...shown],beforeRouting);
modal=false;table.clear();
console.log("PASS dialog channel and offscreen x100, modal mismatch, rejected writes and retry");
// The existence of a registered dialog is independent of its audience.
{
    const rebuild=fs.readFileSync("mod/Presentation.galaxy","utf8")
        .match(/^void ums_rebuildDialogs\([^]*?^\}/m)[0]
        .replace("void ums_rebuildDialogs","function ums_rebuildDialogs")
        .replace(/^(\s*)(?:int|string|bool) /gm,"$1let ");
    let builds=0;
    Object.assign(env,{
        ums_kind:["dialog"],ums_widget:[0],ums_keys:["panel"],ums_reg:1,
        ums_factoryDialog:[()=>{builds++;env.ums_widget[0]=12;shown=[false,true,true];}],
        TriggerExecute(fn,conditions,wait){assert(!conditions&&wait);fn();}
    });
    vm.runInNewContext(rebuild,env);
    for(let i=0;i<100;i++){
        shown=[false,i%2===1,false];
        env.ums_panelIO(12,"dialog_panel",true);
        env.ums_widget[0]=0;
        env.ums_rebuildDialogs();
        env.ums_rebuildDialogs();
        assert.equal(builds,i+1,"recreate hidden or visible dialog exactly once");
        env.ums_panelIO(env.ums_widget[0],"dialog_panel",false);
        assert.deepEqual(shown,[false,false,i%2===1]);
    }
    env.ums_widget[0]=0;
    const saved=memory.get("dialog_panel");
    memory.delete("dialog_panel");
    env.ums_rebuildDialogs();
    assert.equal(builds,100);
    memory.set("dialog_panel","0 1");
    env.ums_rebuildDialogs();
    assert.equal(builds,100);
    assert.match(table.get("UMS.VerifyError"),/Incomplete dialog record/);
    table.clear();
    memory.set("dialog_panel",saved);
    env.ums_factoryDialog[0]=()=>{};
    env.ums_rebuildDialogs();
    assert.match(table.get("UMS.VerifyError"),/dialog_panel/);
    table.clear();
}
console.log("PASS hidden registered dialogs, absent records, seat swaps and failed rebinding");
for (const section of ["UMS12_Staging","UMS12_Recovery"]){
    env.ums_sec=section;
    for(const start of ["","A.dds"]){
        texture=start;
        const initialOrder=priority=start?600:0;
        env.ums_panelIO(12,"a",true);
        texture="B.dds";priority=104;
        env.ums_panelIO(12,"a",false);
        assert.equal(texture,start);
        assert.equal(priority,initialOrder);
        memory.set("a",memory.get("a").split(" ").slice(0,10).join(" "));
        priority=105;
        memory.delete("imga");
        texture="legacy.dds";
        env.ums_panelIO(12,"a",false);
        assert.equal(texture,"legacy.dds");
        assert.equal(priority,105);
    }
}
assert.equal(env.ums_unverified,0);
memory.set("imga","");
reject=true;
env.ums_panelIO(12,"a",false);
assert.equal(env.ums_unverified,1);
console.log("PASS dialog texture clears a future override, preserves missing keys and detects rejected writes");

let parent=17, full=false, calls=0;
Object.assign(env,{
    ums_reg:2,ums_keys:["A","B"],ums_widget:[17,19],ums_kind:["dialog","dialog"],
    DialogGetRelativeDialog:()=>parent,DialogIsFullscreen:()=>full,
    DialogSetFullscreen:(_,v)=>{full=v},DialogSetSize(){},
    DialogSetPositionRelative:(_,anchor,p)=>{parent=p;calls++},
    DialogSetPosition:()=>{parent=0;calls++}
});
reject=false;
for (const section of ["UMS12_Staging","UMS12_Recovery"]){
    env.ums_sec=section;
    env.ums_widget[0]=17;
    parent=17;
    env.ums_panelIO(12,"a",true);
    env.ums_widget[0]=43;
    parent=19; full=true;
    env.ums_panelIO(12,"a",false);
    assert.equal(parent,43);assert.equal(full,false);
    env.ums_widget[0]=0;
    parent=19;
    const before=calls;
    env.ums_panelIO(12,"a",false);
    assert.equal(calls,before);
    parent=0;
    env.ums_panelIO(12,"a",true);
    parent=19;
    env.ums_panelIO(12,"a",false);
    assert.equal(parent,0);
}
console.log("PASS dialog rebinds its original parent across ID changes and clears later relative layout");

priority=550;env.ums_panelIO(12,"p",true);
priority=3;denyOrder=true;
const errors=env.ums_unverified;
env.ums_panelIO(12,"p",false);
assert.equal(env.ums_unverified,errors+1);
console.log("PASS dialog draw order with zero, legacy absence and rejected writes across both banks");

denyOrder=false;
env.ums_overlayCount=1;
env.ums_overlays=[12];
env.ums_masked=true;
env.ums_overlayVisible=[2];
env.ums_browsing=[];
const saveVisibility=fs.readFileSync("mod/Interface.galaxy","utf8")
    .match(/^void ums_overlaySeat\([^]*?^\}/m)[0]
    .replace(/^void ums_overlaySeat\(.+$/m,"function ums_overlaySeat(i,p,visible) {");
vm.runInNewContext(saveVisibility,env);
env.ums_human=p=>p===1;
env.ums_dest=[0,1,2];
env.DialogSetVisible=(id,p,v)=>{assert.equal(p,2);shown[p]=v};
env.DialogIsVisible=(id,p)=>shown[p];
for(let step=0;step<100;step++){
    const user=!!(step%2), computer=!!(step%3);
    shown=[false,false,computer];
    env.ums_overlaySeat(0,1,user);
    env.ums_overlaySeat(0,2,!computer);
    env.ums_panelIO(12,"masked",true);
    env.ums_overlaySeat(0,1,!user);
    shown[2]=!computer;
    env.ums_panelIO(12,"masked",false);
    assert.equal(shown[1],false);
    assert.equal(!!(env.ums_overlayVisible[0]&2),user);
    assert.equal(shown[2],computer);
}
env.ums_dest=[0,2,1];
env.ums_panelIO(12,"masked",false);
assert.equal(shown[2],true);
assert.equal(!!(env.ums_overlayVisible[0]&2),false);
env.ums_dest=[0,1,0];
env.ums_panelIO(12,"masked",false);
console.log("PASS masked dialog x100 keeps inactive seats live, follows seat remap and skips an absent target");

// Only seat 1 has opened a browser. Its logical state is independent
// of the physical hide. The other player still sees the live window.
env.ums_masked=false;
env.ums_browsing[1]=true;
env.ums_dest=[0,1,2];
env.ums_overlaySeat(0,1,true);
shown=[false,false,false];
env.ums_panelIO(12,"private",true);
shown[2]=true;
env.ums_overlaySeat(0,1,false);
env.ums_panelIO(12,"private",false);
assert.equal(shown[1],false);
assert.equal(shown[2],false);
assert.equal(!!(env.ums_overlayVisible[0]&2),true);
env.ums_browsing[1]=false;
console.log("PASS private browser preserves logical dialog visibility during capture and prepare");

// A registered HUD can also be referenced by an isolated or library field.
// Swap seats while the curtain owns both. Neither physical copy may flash.
{
    const previous={...env};
    env.ums_human=()=>true;
    env.ums_dest=[0,2,1];
    env.ums_overlayCount=2;
    env.ums_masked=true;
    env.DialogSetVisible=(_,p,v)=>{shown[p]=v};
    env.UMS_GetMappedPlayer=p=>3-p;
    for(const run of [
        save=>env.UMSL_Widget("alias",12,4,false,save),
        save=>env.UMSL47_ExternalWidget("alias",12,false,save),
    ]){
        for(let i=0;i<100;i++){
            const expected=i%4;
            shown=[false,false,false];
            env.ums_overlays=[12,99];
            env.ums_overlayVisible=[expected<<1,4];
            env.ums_panelIO(12,"registered",true);
            assert.equal(env.ums_i(memory.get("registered"),1),expected<<1);
            run(true);
            assert.equal(bank.get("aliasshow1"),!!(expected&1),"masked P1");
            assert.equal(bank.get("aliasshow2"),!!(expected&2),"masked P2");
            // The overlay registry may have been compacted between snapshots.
            env.ums_overlays=[99,12];
            env.ums_overlayVisible=[4,0];
            const restoreRegistry=()=>env.ums_panelIO(12,"registered",false);
            const restoreAlias=()=>run(false);
            const order=(i&4)?[restoreRegistry,restoreAlias]:[restoreAlias,restoreRegistry];
            for(const apply of order){
                apply();
                assert.deepEqual(shown,[false,false,false]);
                assert.deepEqual(env.ums_overlayVisible,[4,((expected&1)<<2)|(expected&2)]);
            }
        }
        env.ums_masked=false;
        env.ums_browsing[1]=true;
        env.ums_overlays=[12,99];
        env.ums_overlayVisible=[2,4];
        shown=[false,false,false];
        run(true);
        run(false);
        assert.deepEqual(shown,[false,false,true]);
        assert.equal(env.ums_overlayVisible[0],0);
        env.ums_browsing[1]=false;
        env.ums_masked=true;
    }
    Object.assign(env,previous);
}
console.log("PASS masked aliases x200 restore logical visibility with remapped and private seats");

// Simulate one ignored native setter at a time, including default zero offsets.
for (const section of ["UMS12_Staging","UMS12_Recovery"]) {
    env.ums_sec=section;
    env.ums_masked=false;
    env.ums_overlayCount=0;
    env.ums_widget=[17,19];
    env.DialogSetVisible=(_,p,v)=>{shown[p]=v};
    full=false;parent=17;
    for (const [getter,reason] of [
        ["IsEnabled","enabled"],["IsImageVisible","image visible"],
        ["GetTransparency","transparency"],["GetWidth","size"],["GetHeight","size"],
        ["GetAnchor","position"],["GetRelativeAnchor","position"],
        ["GetOffsetX","position"],["GetOffsetY","position"]
    ]) {
        const name="Dialog"+getter, original=env[name];
        env.ums_panelIO(12,"panel",true);
        const before=env.ums_unverified;
        env[name]=id=>getter.startsWith("Is")?!original(id):original(id)+1;
        env.ums_panelIO(12,"panel",false);
        assert.equal(env.ums_unverified,before+1,name);
        assert.equal(table.get("UMS.FieldReport"),"Dialog "+reason+" mismatch panel");
        env[name]=original;
        env.ums_panelIO(12,"panel",false);
        assert.equal(env.ums_unverified,before+1,name);
    }
}
console.log("PASS dialog property mismatches are reported individually on both bank paths");

// Use the full surface path with a child encountered before its parent.
// IDs change on each load and the previous pass must never resolve a stale ID.
{
    const ui=new Map();
    const item=id=>{assert(ui.has(id));return ui.get(id)};
    Object.assign(env,{
        DataTableSetInt:(_,k,v)=>table.set(k,v),DataTableGetInt:(_,k)=>table.get(k)??0,
        DataTableGetString:(_,k)=>table.get(k)??"",
        DialogIsFullscreen:()=>false,DialogGetRenderPriority:()=>0,
        DialogGetWidth:()=>64,DialogGetHeight:()=>96,DialogSetSize(){},
        DialogGetImage:()=>"",DialogGetTitle:()=>"",DialogSetTitle(){},
        DialogGetTransparency:()=>0,DialogSetTransparency(){},
        DialogGetRelativeDialog:id=>item(id).parent,DialogGetRelativeAnchor:id=>item(id).rel,
        DialogGetAnchor:id=>item(id).anchor,DialogGetOffsetX:id=>item(id).x,DialogGetOffsetY:id=>item(id).y,
        DialogSetPosition:(id,a,x,y)=>ui.set(id,{parent:0,anchor:a,x,y,rel:0}),
        DialogSetPositionRelative:(id,anchor,parent,rel,x,y)=>ui.set(id,{parent,anchor,rel,x,y})
    });
    table.clear();bank.clear();
    const initial={parent:23,anchor:2,rel:8,x:-5,y:0};
    const base={parent:0,anchor:0,rel:0,x:0,y:0};
    ui.set(12,initial);ui.set(23,base);
    const transfer=(save,child,parent)=>{
        env.UMSL47_LinkBegin();
        env.UMSL47_DialogSurface("child",child,save);
        if(parent)env.UMSL47_DialogSurface("parent",parent,save);
        env.UMSL47_LinkEnd(save);
    };
    transfer(true,12,23);
    assert.equal(bank.get("childparent"),"parent");
    for(let i=1;i<=100;i++){
        const child=100+i,parent=300+i;
        ui.clear();ui.set(child,base);ui.set(parent,base);
        transfer(false,child,parent);
        assert.deepEqual(item(child),{...initial,parent});
        assert(!table.has("UMS.FieldReport"));
    }
    ui.clear();ui.set(12,base);
    transfer(false,12,0);
    assert.match(table.get("UMS.FieldReport"),/Unregistered relative dialog parent/);
    assert.deepEqual(item(12),base);
    ui.set(23,base);
    env.DialogSetPositionRelative=()=>{};
    transfer(false,12,23);
    assert.match(table.get("UMS.FieldReport"),/layout mismatch/);
    bank.set("childparent","child");
    transfer(false,12,23);
    assert.match(table.get("UMS.FieldReport"),/Invalid relative dialog parent/);
}
console.log("PASS isolated relative dialog x100, child-first, fresh IDs, stale parent, rejected placement and self-link");
