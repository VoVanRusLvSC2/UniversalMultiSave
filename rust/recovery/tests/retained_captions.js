// The engine creates a different ID in each session. Player slots 1 and 2 swap.
const c_maxPlayers=3, c_playerTypeUser=1, c_playerStatusActive=1;
const c_triggerControlTypeLabel=3, c_triggerControlTypeButton=4, c_triggerControlTypeCheckBox=5,
    c_triggerControlTypeListBox=6, c_triggerControlTypePulldown=7, c_triggerControlTypeEditBox=8,
    c_triggerControlTypeSlider=9, c_triggerControlTypeProgressBar=10;
const libA55E0401_gv_ums_src=0, libA55E0401_gv_ums_sec=0, c_triggerControlPropertyText=1;
const bank=new Map(), live=new Map(), key="history_1";
const IntToString=String, UMS_GetMappedPlayer=p=>3-p, PlayerType=()=>1, PlayerStatus=()=>1;
const UMS_LoadInt=k=>bank.get(k)??0, UMS_SaveInt=(k,v)=>bank.set(k,v);
const UMS_SaveText=(k,t)=>bank.set("NameT"+k,t), UMS_LoadText=k=>bank.get("NameT"+k);
const UMS_LoadBool=k=>!!bank.get(k), UMSX_BankKeyExists=(b,s,k)=>bank.has(k);
const DataTableValueExists=(_,k)=>live.has(k), DataTableGetInt=(_,k)=>live.get(k)??0;
const DataTableGetText=(_,k)=>live.get(k), DataTableSetString=(_,k,v)=>live.set(k,v);
const DialogControlGetDialog=id=>7, DialogControlGetType=id=>c_triggerControlTypeLabel;
const UMSF50_MeterRange=()=>true, UMSX_StockPosition47=()=>{}, UMSX_CheckStock47=()=>{}, UMSX_FadePayload=()=>true;
const prefix=(id,p)=>"UMS.ui."+id+"."+p;
function UMSX_DialogControlSetPropertyAsText(id,prop,p,text) {
    live.set(prefix(id,p)+"Prop",16);
    live.set(prefix(id,p)+"Prop16",text);
}
function UMSX_Control(address,id,save) {
    if(save) bank.set(address+"Seats48",7);
    for(let p=1;p<=2;p++) {
        const seat=address+"u"+p, q=save?p:UMS_GetMappedPlayer(p);
        if(save) {
            bank.set(seat+"Type",c_triggerControlTypeLabel+1);
            bank.set(seat+"Flags",10);
            bank.set(seat+"full",2);
        }
        UMSX_Properties(seat,prefix(id,q),id,q,q,save);
    }
}
const phase=(n,parent=7)=>UMSF50_OldChild(key,n,parent,c_triggerControlTypeLabel);
function check(ok) { if(!ok) throw Error(live.get("UMS.VerifyError")||live.get("UMS.Block")||"label mismatch"); }
live.set("UMS.key."+key,1);
UMSX_DialogControlSetPropertyAsText(1,1,1,"");
UMSX_DialogControlSetPropertyAsText(1,1,2,"Стоимость 0");
check(phase(0));
for(let id=2;id<=101;id++) {
    live.clear();
    live.set("UMS.key."+key,id);
    for(let p=1;p<=2;p++) UMSX_DialogControlSetPropertyAsText(id,1,p,"changed");
    check(phase(1) && phase(3) && phase(2));
    check(live.get(prefix(id,1)+"Prop16")==="Стоимость 0");
    check(live.get(prefix(id,2)+"Prop16")==="");
}
check(!phase(2,8));
live.delete(prefix(101,2)+"Prop16");
check(!phase(2));
bank.delete("NameT"+key+"u1Prop16");
check(!phase(1));
