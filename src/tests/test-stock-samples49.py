"""Exercise generated stock reads with live IDs and swapped player seats."""
from pathlib import Path
import quickjs
from widget_vm48 import install

vm=quickjs.Context()
body=Path("ums_scenario/galaxy/StockSample49.galaxy").read_text()
install(vm,body.replace("playergroup group;", "int group;"))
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
    for(let p=1;p<3;p++)live.set("1:6:"+p,p-1);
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
print("PASS typed label, image and button readback, zero defaults, changed IDs, remap and invalid flags x100")
