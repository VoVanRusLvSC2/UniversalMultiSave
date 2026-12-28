"""Preserve repeated image allocations across indexed and scalar timer backgrounds."""
from ums_scenario.compiler.pair_history import render
from ums_scenario.presentation import binding_key
from widget_vm48 import history_vm, install

vm=history_vm()
plans={"gv_slots[i0].panel":("gv_slots[i0].image",3),"gv_timer":("gv_bg",1)}
for piece in render(plans):
    install(vm,piece)
vm.eval("""
const c_triggerControlTypeImage=7,c_invalidDialogControlId=-1;
let gv_timer=-1,gv_bg=-1;
let gv_slots=Array.from({length:3},()=>({panel:-1,image:-1}));
function UMSL47_ForgetControl(id){
    if(!buttons.has(id))throw Error("retiring a stale image");
    buttons.delete(id);
}
function UMSX_DialogDestroy(panel){
    if(!live.delete(panel))throw Error("retiring a stale panel");
}
function UMSX_UI@array(i){
    const s=gv_slots[i];
    s.panel=++seq;live.set(s.panel,String(i));
    s.image=++seq;buttons.set(s.image,{parent:s.panel,kind:7,text:""});
}
function UMSX_UI@scalar(){
    gv_timer=++seq;live.set(gv_timer,"S");
    gv_bg=++seq;buttons.set(gv_bg,{parent:gv_timer,kind:7,text:""});
}
function publish(i,label){
    let id=++seq;
    live.set(id,String(i));
    if(i==="S"){
        gv_timer=UMSF50_Publish("@scalar",gv_timer,id);
        gv_bg=++seq;buttons.set(gv_bg,{parent:id,kind:7,text:label});
    }else{
        const s=gv_slots[i];
        s.panel=UMSF50_Publish("@array_"+i,s.panel,id);
        s.image=++seq;buttons.set(s.image,{parent:id,kind:7,text:label});
    }
}
function snapshot(){
    bank={};
    bank["@scalarLive"]=gv_timer>0;
    for(let i=0;i<3;i++)bank["@array_"+i+"Live"]=gv_slots[i].panel>0;
    if(!UMSF50_FamilyHistory(0))throw Error(error);
    return bank;
}
function restore(record,expected){
    bank=record;
    for(const phase of [1,3,2])if(!UMSF50_FamilyHistory(phase))throw Error(phase+error);
    if([...live.values()].join("")!==expected||buttons.size!==live.size)throw Error("order or count");
    for(const s of [...gv_slots,{panel:gv_timer,image:gv_bg}]){
        if(s.panel>0 ? buttons.get(s.image)?.parent!==s.panel : s.image>0)throw Error("binding");
    }
}
let empty=snapshot();
publish(2,"first");publish("S","timer");publish(2,"new");publish(1,"other");publish("S","next");
let saved=snapshot();
restore(empty,"");
publish(2,"first");publish("S","timer");publish(1,"other");publish(2,"new");publish("S","next");
let alternate=snapshot();
for(let n=0;n<100;n++){
    restore(saved,"2S21S");
    if([...buttons.values()][0].text!=="first"||[...buttons.values()][1].text!=="timer")throw Error("old child data");
    restore(alternate,"2S12S");
    publish(0,"future");
    restore(empty,"");
}
restore(saved,"2S21S");
const old=[...live.keys()].join();
bank.ArtSeq493="bad";
if(UMSF50_FamilyHistory(1)||[...live.keys()].join()!==old)throw Error("invalid key reached mutation");
""".replace("@array",binding_key("gv_slots[i0].panel","Dialog")).replace("@scalar",binding_key("gv_timer","Dialog")))
print("PASS indexed and scalar generation replay, removal, corrupt order, 100 divergent cycles")
