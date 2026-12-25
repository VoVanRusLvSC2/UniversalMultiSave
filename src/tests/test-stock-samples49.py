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
const c_triggerControlTypeImage=2,c_triggerControlTypeButton=1,c_maxPlayers=3;
const c_triggerControlPropertyDesaturationColor=32768,c_triggerControlPropertyAcceptMouseTarget=262144,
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
const UMSX_ObserveColor=observe,UMSX_ObserveInt=observe,UMSX_ObserveBool=observe;
for(let i=0;i<100;i++)for(kind of [1,2]){
    bank.clear();live.clear();
    const props=kind===1?[262144,8388608,16384]:[32768],mask=props.reduce((v,p)=>v|p,0);
    bank.set("kRaw48",kind+2);bank.set("kSeats48",7);
    for(let p=1;p<3;p++)for(let prop of props){
        live.set("1:"+prop+":"+p,prop===32768||prop===8388608?p-1:p===2);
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
    bank.delete("ku2Prop");
    if(UMSF49_SampleRecord("k",0,kind,mask,true))throw Error("missing flags");
    standard=false;
    if(UMSF49_SampleLive("k",1,kind,mask))throw Error("XML");
    standard=true;
    if(UMSF49_SampleLive("k",1,kind,kind===1?32768:16384))throw Error("wrong kind");
}
""")
print("PASS typed image and button readback, zero defaults, changed IDs, remap and invalid flags x100")
