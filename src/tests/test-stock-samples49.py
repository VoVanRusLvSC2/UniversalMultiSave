"""Exercise generated stock reads with live IDs and swapped player seats."""
from pathlib import Path
import quickjs
from widget_vm48 import install
from ums_scenario.presentation import index_table_names

vm=quickjs.Context()
body=Path("ums_scenario/galaxy/StockSample49.galaxy").read_text()
# Packaging must not rewrite a per-seat journal key as a map-owned key.
assert index_table_names(body)==body
install(vm,body.replace("playergroup group;", "int group;"))
install(vm,Path("ums_scenario/galaxy/LiveControl48.galaxy").read_text())
vm.eval("""
let kind=1,standard=true,reads=0;
const bank=new Map(),live=new Map();
const c_triggerControlTypeLabel=3,c_triggerControlPropertyColor=6,c_triggerControlTypeImage=2,c_triggerControlTypeButton=1,c_maxPlayers=3;
const c_triggerControlPropertyImageType=1024,c_triggerControlPropertyTintColor=524288,c_triggerControlPropertyDesaturationColor=32768,c_triggerControlPropertyAcceptMouseTarget=262144,
      c_triggerControlPropertyAllowedButtons=8388608,c_triggerControlPropertyClickOnDown=16384;
const UMS_LoadInt=k=>bank.get(k)||0, UMS_LoadColor=UMS_LoadInt, UMS_LoadBool=k=>!!bank.get(k);
const DialogControlGetType=()=>kind,UMSX_StandardControl=()=>standard,IntToString=String;
const c_playerTypeUser=1,c_playerStatusActive=1,PlayerType=()=>1,PlayerStatus=()=>1;
const DataTableSetString=()=>{},UMS_GetMappedPlayer=p=>3-p,PlayerGroupSingle=p=>p;
const UMS_SaveInt=(k,v)=>bank.set(k,v),c_invalidDialogControlId=0;
const journal=new Set();
const DataTableValueExists=(_,k)=>journal.has(k);
let releases=[];
const UMS_RegisterControl=(k,id)=>releases.push([k,id]),UMSL47_ForgetControl=id=>releases.push(id),DialogControlDestroy=id=>releases.push(id);
function get(id,prop,p){
    if(!standard||!live.has(id+":"+prop+":"+p))throw Error("unexpected property read");
    reads++;
    return live.get(id+":"+prop+":"+p);
}
const DialogControlGetPropertyAsBool=get,DialogControlGetPropertyAsInt=get,DialogControlGetPropertyAsColor=get;
function observe(id,prop,p,v){
    let k="ku"+p+"Prop";
    bank.set(k,UMS_LoadInt(k)|prop);
    bank.set(k+prop,v);
}
function DataTableSetColor(_,name,value){
    const p=name.split(".")[3].slice(0,-1);
    bank.set("ku"+p+"HasC",true);bank.set("ku"+p+"C",value);
}
const UMSX_ObserveColor=observe,UMSX_ObserveInt=observe,UMSX_ObserveBool=observe;
kind=3;
for(let i=0;i<100;i++){
    bank.clear();live.clear();
    bank.set("kRaw48",5);bank.set("kSeats48",7);
    for(let p=1;p<3;p++){
        live.set("1:6:"+p,p-1);
        journal.add("UMS.ui.1."+p+"C");
        journal.add("UMS.ui.2."+p+"C");
    }
    if(!UMSF49_SampleLive("k",1,3,1))throw Error("label capture");
    live.clear();
    if(!UMSF49_SampleRecord("k",0,3,1,true))throw Error("label preflight");
    for(let p=1;p<3;p++)live.set("2:6:"+(3-p),bank.get("ku"+p+"C"));
    if(!UMSF49_SampleRecord("k",2,3,1,false))throw Error("label read");
    live.set("2:6:2",2);
    if(UMSF49_SampleRecord("k",2,3,1,false))throw Error("future label tint");
    bank.delete("ku2HasC");
    if(UMSF49_SampleRecord("k",0,3,1,true))throw Error("missing label");
}
for(let i=0;i<100;i++){
    bank.clear();live.clear();journal.clear();releases=[];
    bank.set("kRaw48",5);bank.set("kSeats48",7);
    if(UMSF49_SampleLive("k",1,3,1))throw Error("unknown origin");
    journal.add("UMS.ctor.1");
    journal.add("UMS.ui.1.1C");live.set("1:6:1",0);
    if(!UMSF49_SampleLive("k",1,3,1)||!UMSF49_SampleRecord("k",0,3,1,true)) throw Error("mixed label");
    if(bank.get("ku1Tint52")!==2||bank.get("ku2Tint52")!==1)throw Error("inheritance markers");
    journal.add("UMS.ui.3.2C");live.set("3:6:2",0);
    if(UMSF53_ResetInherited("k",3)!==3||releases.length||!UMSF49_SampleRecord("k",3,3,1,false))throw Error("unnecessary replacement");
    journal.add("UMS.ui.3.1C");
    if(UMSF49_SampleRecord("k",3,3,1,false))throw Error("future tint");
    if(UMSF53_ResetInherited("k",3)!==0||JSON.stringify(releases)!=='[["k",0],3,3]')throw Error("label release");
    bank.delete("ku2Tint52");
    if(UMSF49_SampleRecord("k",0,3,1,true))throw Error("missing marker");
}
for(let i=0;i<100;i++)for(const prop of [32768,524288,262144]){
    bank.clear();live.clear();journal.clear();releases=[];
    kind=prop===262144?1:2;
    bank.set("kRaw48",kind+2);bank.set("kSeats48",7);
    journal.add("UMS.ctor.1");
    journal.add("UMS.ui.1.1Prop"+prop);
    live.set("1:"+prop+":1",0);
    const before=reads;
    if(!UMSF49_SampleLive("k",1,kind,prop)||reads!==before+1)throw Error("cold property");
    if(bank.get("ku2Unset53")!==prop||!UMSF49_SampleRecord("k",0,kind,prop,true))throw Error("missing inheritance");
    live.set("3:"+prop+":2",0);
    journal.add("UMS.ui.3.2Prop"+prop);
    if(!UMSF49_SampleRecord("k",3,kind,prop,false)||UMSF53_ResetInherited("k",3)!==3)throw Error("swapped stock property");
    journal.add("UMS.ui.3.1Prop"+prop);
    if(UMSF49_SampleRecord("k",3,kind,prop,false)||UMSF53_ResetInherited("k",3)!==0||releases.length!==3)throw Error("stale override");
    bank.set("ku1Unset53",prop);
    if(UMSF49_SampleRecord("k",0,kind,prop,true))throw Error("contradictory flag");
    bank.delete("ku1Unset53");bank.set("ku2Unset53",1);
    if(UMSF49_SampleRecord("k",0,kind,prop,true))throw Error("unknown flag");
    bank.delete("ku2Unset53");
    if(UMSF49_SampleRecord("k",0,kind,prop,true))throw Error("missing inherited flag");
}
journal.clear();
for(let i=0;i<100;i++)for(const props of [[1024],[1024,262144,8388608,16384],[262144,8388608,16384],[32768],[524288],[524288,32768]]){
    bank.clear();live.clear();
    kind=props[0]===262144||props[0]===1024?1:2;
    const mask=props.reduce((v,p)=>v|p,0);
    bank.set("kRaw48",kind+2);bank.set("kSeats48",7);
    for(let p=1;p<3;p++)for(let prop of props){
        live.set("1:"+prop+":"+p,prop===1024||prop===32768||prop===524288||prop===8388608?p-1:p===2);
    }
    if(!UMSF49_SampleLive("k",1,kind,mask))throw Error("capture");
    live.clear();
    if(!UMSF49_SampleRecord("k",0,kind,mask,true))throw Error("preflight");
    for(let p=1;p<3;p++)for(let prop of props){
        live.set("2:"+prop+":"+(3-p),bank.get("ku"+p+"Prop"+prop));
    }
    if(!UMSF49_SampleRecord("k",2,kind,mask,false))throw Error("remap");
    live.set("2:"+props[0]+":2",1);
    if(UMSF49_SampleRecord("k",2,kind,mask,false))throw Error("stale property");
    if(props.includes(1024)){
        live.set("2:1024:2",0);
        live.set("2:1024:1",0);
        if(UMSF49_SampleRecord("k",2,kind,mask,false))throw Error("lost second seat image mode");
    }
    bank.delete("ku2Prop");
    if(UMSF49_SampleRecord("k",0,kind,mask,true))throw Error("missing flags");
    standard=false;
    if(UMSF49_SampleLive("k",1,kind,mask))throw Error("XML");
    standard=true;
    if(UMSF49_SampleLive("k",1,kind,kind===1?32768:16384))throw Error("wrong kind");
}
""")
print("PASS typed label, image and button readback, inherited tint, changed IDs, remap and invalid flags x100")
vm.eval("""
const libA55E0401_gf_GuiGet=k=>String(bank.get(k.slice(1))??"");
kind=2;
for(let n=0;n<100;n++){
    bank.clear();live.clear();journal.clear();
    bank.set("kChild",1);
    if(!UMSF66_ActiveImage("k",0,1)||UMSF66_ActiveImage("k",2,2))throw Error("vacancy");
    bank.set("kChild",2);bank.set("kSeats48",7);
    journal.add("UMS.ui.1.1Prop32768");
    const before=reads;
    if(UMSF66_ActiveImage("k",1,0)||reads!==before)throw Error("unsampled active seat");
    journal.add("UMS.ui.1.2Prop32768");
    for(let p=1;p<3;p++){
        live.set("1:32768:"+p,n+p);
        live.set("2:32768:"+(3-p),n+p);
    }
    if(!UMSF66_ActiveImage("k",1,0)||!UMSF66_ActiveImage("k",0,1)||!UMSF66_ActiveImage("k",2,2))throw Error("active seats");
    live.set("2:32768:2",0);
    if(UMSF66_ActiveImage("k",2,2))throw Error("future desaturation color");
    for(const [key,value] of [["kRaw48",1],["ku1Unset53",32768],["kChild",0]]){
        const old=bank.get(key);
        bank.set(key,value);
        if(UMSF66_ActiveImage("k",0,1))throw Error("invalid "+key);
        bank.set(key,old);
    }
}
""")
print("PASS active image color on direct children, absent seat, remap and stale state x100")
