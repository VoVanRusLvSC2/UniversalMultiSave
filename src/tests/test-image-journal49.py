"""Run the actual journal guards with a remapped two-player UI."""
import quickjs
from ums_scenario.templates import galaxy
from widget_vm48 import install

vm = quickjs.Context()
install(vm, galaxy("WidgetArtwork48").split("string UMSL48_Artwork")[0])
install(vm, galaxy("CheckStartupImage").replace("fixed left;", "int left;"))
vm.eval("""
const bank=new Map(),table=new Map(),errors=[];
const c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1,c_triggerControlTypeImage=7;
const PlayerType=()=>1,PlayerStatus=()=>1,DialogControlGetType=()=>7,IntToString=String;
const UMS_GetMappedPlayer=p=>3-p,DialogControlGetWidth=()=>32,DialogControlGetHeight=()=>16;
const UMS_LoadInt=k=>bank.get(k)||0,UMS_LoadReal=UMS_LoadInt,UMS_LoadBool=k=>!!bank.get(k);
const UMS_LoadString=k=>bank.get(k),DataTableGetString=(_,k)=>table.get(k);
const DataTableGetFixed=DataTableGetString,DataTableValueExists=(_,k)=>table.has(k);
const DataTableSetString=(_,k,msg)=>errors.push(msg);
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
function UMSX_BankKeyExists(a,b,k){return bank.has(k.slice(1))}
for(let n=1;n<=100;n++){
    const id=10+n,key="row"+n;
    for(let p=1;p<=2;p++){
        const k=key+"u"+p,image=p===1?"":"art"+n;
        for(const [suffix,v] of Object.entries({Type:8,HasImage:true,Image:image,HasW:true,W:32,H:16}))
            bank.set(k+suffix,v);
        table.set("UMS.ui."+id+"."+(3-p)+"Image",image);
    }
    UMSL48_CheckArtwork(key,id);
    if(!UMSL48_HasArtwork(key))throw Error("rejected empty texture");
    UMSX_CheckStartupImage47(key,id);
    if(errors.length)throw Error(errors[0]);
    const entry="UMS.ui."+id+".2Image";
    table.set(entry,"future");
    UMSX_CheckStartupImage47(key,id);
    if(!errors.pop()?.includes("journal mismatch"))throw Error("wrong artwork passed");
    table.set(entry,"");
    UMSX_CheckStartupImage47(key,id);
    if(errors.length)throw Error(errors[0]);
    table.delete(entry);
    UMSL48_CheckArtwork(key,id);
    if(!errors.pop()?.includes("Missing UI artwork"))throw Error("missing capture passed");
    bank.delete(key+"u1Image");
    if(UMSL48_HasArtwork(key))throw Error("truncated bank passed");
}
""")
print("PASS indexed image guards x100 with remapped players, empty textures and damaged records")
