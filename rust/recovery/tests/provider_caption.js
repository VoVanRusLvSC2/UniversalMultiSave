// Deterministic two-seat engine double. Touching a retired ID is an error.
const c_maxPlayers=3, c_playerTypeUser=1, c_playerStatusActive=1;
const c_triggerControlTypeLabel=9, c_triggerControlPropertyText=16, c_invalidDialogControlId=-1;
const libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0;
const IntToString=String, PlayerType=()=>1, PlayerStatus=()=>1;
const PlayerGroupSingle=p=>p, PlayerGroupAll=()=>0, UMS_GetMappedPlayer=p=>3-p;
let hud={caption:-1}, uxDialogEpoch=1, birth=0, parent=0, label=0;
let state, bank={}, mem={}, error="";
function assert(expected, reason) { if(!expected) throw Error(reason+" "+error); }
function DialogCreate() {
    parent=++birth;
    state=[null,...[1,2].map(()=>({show:false,enabled:true,visible:true,x:0,y:0}))];
    return parent;
}
function UMSX_libNtve_gf_CreateDialogItemLabel(id) { assert(id===parent,"parent");label=++birth;return label; }
function UMSX_DialogDestroy(id) { assert(id===parent,"owner");parent=label=0; }
function DialogControlGetDialog(id) { assert(id===label && id>0,"retired");return parent; }
const DialogControlLastCreated=()=>label, DialogControlGetType=()=>9;
const DialogGetWidth=()=>300, DialogGetHeight=()=>90, DialogIsModal=()=>true;
const DialogSetImageVisible=()=>{}, DialogIsImageVisible=()=>false;
const UMSX_libNtve_gf_SetDialogItemStyle=()=>{}, libNtve_gf_SetDialogItemBorderImage=()=>{};
const DialogIsVisible=(id,p)=>state[p].show, DialogControlIsVisible=(id,p)=>state[p].visible;
const DialogControlIsEnabled=(id,p)=>state[p].enabled, DialogControlGetAnchor=()=>2;
const DialogControlGetOffsetX=(id,p)=>state[p].x, DialogControlGetOffsetY=(id,p)=>state[p].y;
const UMSX_DialogControlSetPosition=(id,p,a,x,y)=>Object.assign(state[p],{x,y});
const DialogSetVisible=(id,p,v)=>state[p].show=v;
const UMSX_DialogControlSetVisible=(id,p,v)=>state[p].visible=v;
const UMSX_DialogControlSetEnabled=(id,p,v)=>state[p].enabled=v;
const DataTableSetString=(_,k,v)=>error=v;
const DataTableValueExists=(_,k)=>k in mem, DataTableGetText=(_,k)=>mem[k];
function UMSX_libNtve_gf_SetDialogItemText(id,value,p) {
    mem["UMS.ui."+id+"."+p+"Prop16"]=state[p].text=value;
}
function UMSX_RememberText(id,t,_,value) {
    for(let p=1;p<=2;p++) UMSX_libNtve_gf_SetDialogItemText(id,value,p);
}
const UMSX_BankKeyExists=(a,b,k)=>k in bank;
const UMS_SaveInt=(k,v)=>bank["I"+k]=v, UMS_LoadInt=k=>bank["I"+k]||0;
const UMS_SaveText=(k,v)=>bank["NameT"+k]=v, UMS_LoadText=k=>bank["NameT"+k];

const transfer=UMSP56TestWindow;
assert(transfer(0),"empty capture");
const before={...bank};
UMSX_libNtve_gf_CreateDialogItemLabel(DialogCreate());
hud.caption=label;
UMSP56TestAdopt();
Object.assign(state[1],{show:true,x:-65,y:-8});
Object.assign(state[2],{visible:false,enabled:false});
UMSX_libNtve_gf_SetDialogItemText(label,"01:23",1);
UMSX_libNtve_gf_SetDialogItemText(label,"",2);
assert(transfer(0),"capture");
const saved={...bank};
for(let i=0;i<100;i++) {
    UMSX_libNtve_gf_SetDialogItemText(label,"future",2);
    state[1].enabled=true;
    state[2].x=77;
    const generation=birth;
    if(i===50) { uxDialogEpoch++;label=parent=0; }
    assert(transfer(1) && transfer(2) && transfer(3),"restore");
    assert(birth===generation+(i===50?2:0),"duplicate");
    assert(state[2].text==="01:23" && state[2].x===-65 && state[2].show,"mapped seat");
    assert(state[1].text==="" && !state[1].visible && !state[1].enabled,"defaults");
}
state[1].x=9;
assert(!transfer(3),"readback mismatch");
for(const key of ["NameTTestu2","ITestu1x","ITestu1flags","ITestcaption56"]) {
    bank={...saved};delete bank[key];
    assert(!transfer(1) && state[1].x===9,"corrupt preflight "+key);
}
bank=before;
assert(transfer(1) && transfer(2) && transfer(3) && label===0,"future removal");
bank=saved;
assert(transfer(1) && transfer(2) && transfer(3),"republish");
