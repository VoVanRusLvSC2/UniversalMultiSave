"""NativeLib constructor arguments must survive a later move and resize."""
from pathlib import Path
import re
import quickjs
from ums_scenario.frontend.recovery_ast import verify_worker

source = Path("mod/Tracked.galaxy").read_text("utf-8-sig")
def function(name):
    body = re.search(r"^\w+ "+name+r"\(.*?^}",source,re.S|re.M)[0]
    verify_worker(body)
    body = re.sub(r"^\w+ (\w+)\(",r"function \1(",body)
    body = re.sub(r"^    (?:int|string|playergroup) ","    let ",body,flags=re.M)
    return re.sub(r"\b(?:int|bool|text|color|fixed|string|playergroup) (?=\w+[,)])","",body)

names=["UMSX_LayoutKey","UMSX_InitialLayout","UMSX_Layout","UMSX_State"]
names += ["UMSX_libNtve_gf_CreateDialogItem"+kind for kind in ("Button","Label","Image")]
vm=quickjs.Context()
vm.eval("""
let table=new Map(),bank=new Map(),writes=[],made=0,next=7,uxUnknown=0;
const c_maxPlayers=5,c_playerTypeUser=1,c_playerStatusActive=1;
const c_triggerControlPropertyText=1,c_triggerControlPropertyTooltip=2,
      c_triggerControlPropertyHoverImage=3,c_triggerControlPropertyImageType=4,
      c_triggerControlPropertyTiled=5,c_triggerControlPropertyBlendMode=6;
const PlayerType=p=>p===4?0:1,PlayerStatus=p=>p===2?0:1;
const IntToString=String,StringToInt=Number,StringWord=(s,n)=>s.split(" ")[n-1];
function ColorWithAlpha(...args){return args.join(",")}
function PlayerGroupAll(){return "all"}
function PlayerGroupSingle(p){return p}
function create(){made++;return next}
const libNtve_gf_CreateDialogItemButton=create,libNtve_gf_CreateDialogItemLabel=create,
      libNtve_gf_CreateDialogItemImage=create;
function store(_,k,v){table.set(k,v)}
const DataTableSetInt=store,DataTableSetColor=store,DataTableSetString=store;
const DataTableValueExists=(_,k)=>table.has(k),DataTableGetInt=(_,k)=>table.get(k),
      DataTableGetString=(_,k)=>table.get(k);
function remember(...args){writes.push(args)}
const UMSX_ObserveInt=remember,UMSX_ObserveBool=remember,UMSX_ObserveString=remember,
      UMSX_RememberImage=remember,UMSX_RememberText=remember;
function UMSX_Appearance(){}
function UMSX_UIFlags(){return 15}
function UMSX_ApplyFlags(){}
const UMS_SaveInt=(k,v)=>bank.set(k,v),UMS_SaveBool=UMS_SaveInt,UMS_SaveString=UMS_SaveInt;
const UMS_LoadInt=k=>bank.get(k)||0,UMS_LoadBool=UMS_LoadInt,UMS_LoadString=k=>bank.get(k)||"";
const UMSX_DialogControlSetPosition=remember,UMSX_DialogControlSetSize=remember;
"""+"\n".join(function(n) for n in names)+"""
for(let i=0;i<100;i++){
    bank.clear();table.clear();writes=[];made=0;
    next=7;
    const transparent=ColorWithAlpha(0,0,0,0);
    UMSX_libNtve_gf_CreateDialogItemButton(10,0,41,2,-3,14,"","buy","hover");
    next=8;
    UMSX_libNtve_gf_CreateDialogItemImage(10,32,0,5,0,-8,"help","image",7,false,transparent,4);
    next=9;
    UMSX_libNtve_gf_CreateDialogItemLabel(10,16,11,3,7,-4,"label",transparent,false,0);
    if(made!==3 || table.has("UMS.ui.9.1C") || table.get("UMS.ui.8.3C")!==transparent)
        throw Error("wrong initial color");
    if(table.has("UMS.ui.7.2W") || table.has("UMS.ui.7.4W"))throw Error("wrong audience");
    for(let expected of [[7,3,"all","hover"],[8,2,"all","help"],[8,4,"all",7],
                         [8,5,"all",false],[8,6,"all",4]]){
        if(!writes.some(x=>JSON.stringify(x)===JSON.stringify(expected)))throw Error("missing "+expected);
    }
    const size=table.size,count=writes.length;
    next=0;
    UMSX_libNtve_gf_CreateDialogItemImage(0,0,0,0,0,0,"","",0,false,transparent,0);
    if(table.size!==size || writes.length!==count) throw Error("invalid id was recorded");
    for(let [id,w,h,a,x,y] of [[7,0,41,2,-3,14],[8,32,0,5,0,-8],[9,16,11,3,7,-4]]){
        UMSX_State("k",id,1,1,true);
        table.set("UMS.ui."+id+".1W",555);
        table.set("UMS.pos."+id+".1","1 0 90 91");
        writes=[];
        UMSX_State("k",id+100,3,3,false);
        UMSX_Layout("k",id+100,3,false);
        if(JSON.stringify(writes)!==JSON.stringify([[id+100,3,w,h],[id+100,3,a,x,y]]))
            throw Error("future geometry survived "+JSON.stringify(writes));
    }
}
""")
print("PASS NativeLib geometry x100, remap, image properties, transparent label sentinel and failed constructor")
