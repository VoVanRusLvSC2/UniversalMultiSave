// Exercise generated actions, ownership checks and the fresh-session UI factory.
import assert from "node:assert/strict";
import {execFileSync} from "node:child_process";
import vm from "node:vm";

const fixture = String.raw`
struct gs_Map {
    revealer[9] lv_bridge;
    revealer lv_flag;
    revealer lv_dormant;
    int lv_dialog;
    int lv_image;
};
gs_Map gv_stage;
int gf_Panel(string lp_file,int lp_width) {
    int lv_image;
    lv_image=c_invalidDialogControlId;
    DialogCreate(640, 480, c_anchorCenter, 0, 0, true);
    DialogSetVisible(DialogLastCreated(),PlayerGroupAll(),true);
    libNtve_gf_CreateDialogItemImage(DialogLastCreated(),lp_width,lp_file);
    return lv_image;
}
void Start(int who) {
    VisRevealerCreate(who, RegionFromId(42));
    gv_stage.lv_bridge[who] = VisRevealerLastCreated();
    VisRevealerCreate(2, RegionFromId(44));
    gv_stage.lv_flag = VisRevealerLastCreated();
    gf_Panel("panel.dds",355);
    gv_stage.lv_dialog = DialogLastCreated();
    gv_stage.lv_image = DialogControlLastCreated();
}
void Stop(int who) {
    VisRevealerDestroy(gv_stage.lv_bridge[who]);
    VisRevealerDestroy(VisRevealerLastCreated());
}
`;
const script=execFileSync("python",["-c",[
    "from ums_scenario.analysis import vision",
    "from ums_scenario.analysis.ui_factory import image_builders",
    "from ums_scenario.presentation import observe_actions",
    "from ums_scenario.templates import Lifecycle",
    "from ums_scenario.fields import generate",
    "import sys",
    "s=sys.stdin.read()",
    "plan=Lifecycle()",
    "regions=vision.regions(s)",
    "assert len(regions)==2",
    "assert not vision.regions(s+'VisRevealerEnable(gv_stage.lv_flag,false);')",
    "assert not vision.emit(regions,s,Lifecycle())[1]",
    "assert not image_builders(s.replace('return lv_image;', 'Reward(); return lv_image;'))",
    "assert not image_builders(s.replace('355','Reward()'))",
    "changed=observe_actions(s,{},{},{},True)",
    "helpers,managed=vision.emit(regions,changed,plan)",
    "adapter,report=generate(s,[],[],expanded=True,lifecycle=plan,owners=managed)",
    "assert 'UMSR_LoadVision();' in plan.restore",
    "assert 'UMSR_SaveVision();' in plan.capture",
    "assert 'UMSR_DropVision(VisRevealerLastCreated())' in changed",
    "assert 'Absent only' in report",
    "print(helpers,adapter,sep=chr(10))"
].join("\n")],{input:fixture,encoding:"utf8"});

const live=new Set(),bank=new Map(),messages=new Map();
const state={lv_bridge:Array(9).fill(null),lv_flag:null,lv_dormant:null,lv_dialog:0,lv_image:0};
let map=p=>p, draws=0;
const api={
    gv_stage:state, UMS_GetMappedPlayer:p=>map(p), RegionFromId:i=>i,
    VisRevealerCreate(p,id){const h={p,id};live.add(h);return h},
    VisRevealerDestroy(h){assert(live.delete(h),"double destruction")},
    DataTableSetString:(_,k,v)=>messages.set(k,v),
    DialogCreate(){draws++},DialogLastCreated:()=>97,DialogControlLastCreated:()=>98,
    DialogSetVisible(){},PlayerGroupAll:()=>1,c_anchorCenter:0,
    libNtve_gf_CreateDialogItemImage(id,w,file){assert.deepEqual([id,w,file],[97,355,"panel.dds"])},
    UMSX_Control(){},IntToString:String,StringToInt:Number,
    StringWord:(s,i)=>s.split(" ")[i-1]??"",StringLength:s=>s.length,
    StringSub:(s,a,b)=>s.slice(a-1,b),StringFind:(s,v)=>s.indexOf(v)+1,
    libA55E0401_gv_ums_src:1, libA55E0401_gv_ums_sec:"Test",
    libA55E0401_gf_GuiGet:key=>key.startsWith("B") ?
        (bank.has("Bool"+key.slice(1)) ? String(Number(bank.get("Bool"+key.slice(1)))) : "") : bank.get(key)??"",
    UMSX_BankKeyExists:(_,section,key)=>bank.has(key)
};
for(const kind of ["Int","Bool","String"]){
    api["UMS_Save"+kind]=(k,v)=>bank.set(kind+k,v);
    api["UMS_Load"+kind]=k=>bank.get(kind+k);
}
const bodies=script.match(/^(?:void|bool) (?:UMSF49_WindowRecord|UMSF50_BuilderSurface|UMSR_\w+|UMS_Auto(?:Save|CheckFields|PrepareFields)|UMSX_UI\w+)\([^]*?^}/gm);
const model=bodies.join("\n")
    .replace(/^(?:void|bool) (\w+)\(([^)]*)\) ?\{/gm,(_,name,args)=>"function "+name+"("+args.replace(/\w+ (\w+)/g,"$1")+") {")
    .replace(/^(\s*)(?:int|string) /gm,"$1let ");
vm.runInNewContext(model,api);
state.lv_flag=api.VisRevealerCreate(2,44);
state.lv_bridge[2]=api.VisRevealerCreate(2,42);
api.UMSR_SaveVision();
api.UMSR_DropVision(state.lv_flag);
api.UMSR_DropVision(state.lv_bridge[2]);
assert.equal(live.size,0);
map=p=>p===2?4:p;
for(let i=0;i<20;i++){
    state.lv_bridge[3]=api.VisRevealerCreate(3,42);
    api.UMSR_LoadVision();
    assert.equal(state.lv_bridge[3],null);
    assert.equal(state.lv_bridge[4].p,4);
    assert.equal(state.lv_bridge[4].id,42);
    assert.equal(state.lv_flag.p,4);
    assert.equal(live.size,2);
}
map=p=>p===2?12:p;
api.UMSR_LoadVision();
assert.equal(messages.get("UMS.Block"),"Invalid vision owner");
console.log("PASS vision rollback x20, future region removed, mapped players and invalid owner rejected");
messages.clear();
state.lv_dormant={};
api.UMS_AutoSave();
assert.match(messages.get("UMS.Block"),/lv_dormant/);
state.lv_dormant=null;
messages.clear();
state.lv_dialog=97;state.lv_image=98;
api.UMS_AutoSave();
assert.equal(messages.size,0);
// The adapter saves presence. The mod also captures these four keys.
const key=script.match(/UMSF50_BuilderSurface\("(A\w+)",0,true\)/)[1];
bank.set("dialog_"+key,"1 0 640 480 0 0 0 1.0 0 1 1 1 0 1");
bank.set("NameUIdialog_"+key,"");
bank.set("imgdialog_"+key,"");
assert.equal(api.UMS_AutoCheckFields(false,true),false);
assert.match(messages.get("UMS.Block"),/Invalid builder layout/);
messages.clear();
bank.set("layoutdialog_"+key,"0 absolute");
assert(api.UMS_AutoCheckFields(false,true));
state.lv_dialog=state.lv_image=0;
api.UMS_AutoPrepareFields();
api.UMS_AutoPrepareFields();
assert.equal(draws,1);
assert.deepEqual([state.lv_dialog,state.lv_image],[97,98]);
bank.set("StringBindings19","stale");
assert.equal(api.UMS_AutoCheckFields(false,true),false);
assert.match(messages.get("UMS.Block"),/field layout/);
console.log("PASS guarded null vision, schema preflight and image panel recreated once without mission actions");
