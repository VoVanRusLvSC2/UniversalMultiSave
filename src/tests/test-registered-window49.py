"""Run the emitted window checks against a remapped player and changing handles."""
import re
import quickjs
from widget_vm48 import install
from ums_scenario.templates import galaxy

vm = quickjs.Context()
install(vm, galaxy("RegisteredWindow49"))
vm.eval("""
const c_invalidDialogId=-1,UMS_SaveInt=(k,v)=>bank[k]=v;
let bank={Slot47:2,UILive:true,Seats47:3,UID47:1,surfmode:1,surfChannel:"0 2",surfOrder:"0",
          surfw:40,surfh:20,surfa:4,surfx:0,surfy:0,surfimg:"",surfalpha:0,show1:false};
let id=1, visible=false, error="";
const c_maxPlayers=16,c_playerTypeUser=1,c_playerStatusActive=1;
const UMS_LoadInt=k=>bank[k]||0,UMS_LoadReal=UMS_LoadInt,UMS_LoadString=k=>bank[k]||"";
const UMS_LoadBool=k=>!!bank[k],IntToString=String;
const UMSL47_Owns=(k,c,i)=>i===id, UMSL47_DialogLive=i=>i===id;
const DialogIsEnabled=()=>false,DialogIsImageVisible=()=>false,DialogIsFullscreen=()=>false;
const DialogGetWidth=()=>40,DialogGetHeight=()=>20,DialogGetAnchor=()=>4;
let relative=0, epoch=1, umsl47DialogEpoch=1;
const DataTableValueExists=(_,k)=>k==="UMS47.ParentKey.parent";
const DataTableGetInt=(_,k)=>k==="UMS47.ParentKey.parentI"?999:epoch;
const DialogGetRelativeAnchor=()=>4,DialogGetRelativeDialog=()=>relative,DialogGetOffsetX=()=>0,DialogGetOffsetY=()=>0;
const DialogGetImage=()=>"",DialogGetTransparency=()=>0,DialogGetRenderPriority=()=>0;
const DialogIsOffscreen=()=>false,DialogIsModal=()=>true,DialogGetChannel=()=>0;
const UMSX_OverlayIndex=()=>-1,UMS_GetMappedPlayer=p=>p===1?3:0,PlayerType=()=>1,PlayerStatus=()=>1;
function UMSX_WindowVisibility(i,o,q,read,v){
    if(q!==3 || !read || i!==id) throw Error("wrong player, stale handle or mutating verification");
    return visible;
}
function DataTableSetString(_,key,msg){error=key}
for(let n=0;n<100;n++){
    id++;
    if(!UMSF49_WindowSurface("",0,true)) throw Error("preflight");
    if(!UMSF49_WindowSurface("",id,false)) throw Error("hidden");
    visible=true;
    if(UMSF49_WindowSurface("",id,false)||error!=="UMS.VerifyError") throw Error("future visibility");
    bank.show1=true;
    if(!UMSF49_WindowSurface("",id,false)) throw Error("shown");
    visible=bank.show1=false;
}
""")
assert not vm.eval('UMSF49_WindowSurface("",id-1,false)')
assert not vm.eval('bank.surfmode=3; UMSF49_WindowSurface("",0,true)')
assert vm.eval('bank.surfparent="parent"; bank.surfra=4; relative=999; UMSF49_WindowSurface("",id,false)')
assert not vm.eval('epoch++; UMSF49_WindowSurface("",id,false)')
assert not vm.eval('epoch--; relative=888; UMSF49_WindowSurface("",id,false)')
assert not vm.eval('bank.UID47=0; UMSF49_WindowSurface("",0,true)')
assert vm.eval('error==="UMS.Block"')
assert vm.eval('UMSF49_SaveEmptyWindow("",0); bank.Slot47=1; bank.UILive=false; UMSF49_WindowSurface("",0,false)')
assert not vm.eval('UMSF49_WindowSurface("",id,false)')
print("PASS registered window readback, seat remap, damaged flags and 100 ID changes")
vm.eval("""
for(let i=0;i<100;i++){
    for(let value of [0,c_invalidDialogId]){
        UMSF49_SaveEmptyWindow("",value);
        if(!UMSF49_WindowSurface("",999,true)) throw Error("preflight");
        if(UMSF49_WindowSurface("",value===0?-1:0,false)) throw Error("wrong sentinel");
        if(!UMSF49_WindowSurface("",UMSF49_EmptyWindow(""),false)) throw Error("lost sentinel");
    }
}
""")
assert not vm.eval('bank.Empty49=0; UMSF49_WindowSurface("",0,true)')
from ums_scenario.frontend.recovery_ast import index
from ums_scenario.analysis.registered_effects import isolated_windows
for body,expected in [
    ("if (DialogControlGetDialog(EventDialogControl())==a) { return; }",True),
    ("if (a!=DialogControlGetDialog(EventDialogControl())) { return; }",True),
    ("if (DialogControlGetDialog(b)==a) { return; }",False),
    ("if (DialogControlGetDialog(EventDialogControl(1))==a) { return; }",False),
    ("if (a>DialogControlGetDialog(EventDialogControl())) { return; }",False),
    ("DialogDestroy(a); a=c_invalidDialogId;",True),
    ("DialogDestroy(a); DialogDestroy(b); b=c_invalidDialogId; a=c_invalidDialogId;",True),
    ("DialogDestroy(b); a=c_invalidDialogId;",False),
    ("DialogDestroy(a); Wait(1.0,0); a=c_invalidDialogId;",False),
    ("if (true) { DialogDestroy(a); } a=c_invalidDialogId;",False),
    ("a=c_invalidDialogId;",False),
]:
    source="int a; int b; void Run(){ DialogCreate(1,1,1,0,0,true); a=DialogLastCreated(); "+body+" }"
    tree=index(re.sub(r"\b([ab])\b",r"gv_\1",source))
    assert not tree["errors"]
    assert ("gv_a" in isolated_windows(tree["widgets"],[]))==expected, body
for definition in ("int EventDialogControl(){return 1;}", "int DialogControlGetDialog(int x){return x;}"):
    tree=index(definition+" int gv_a; void Run(){ DialogCreate(1,1,1,0,0,true); gv_a=DialogLastCreated(); "
               "if (DialogControlGetDialog(EventDialogControl())==gv_a) { return; } }")
    assert not tree["errors"] and "gv_a" not in isolated_windows(tree["widgets"], [])
shadowed = index("int gv_a; void Run(int c_invalidDialogId){ DialogCreate(1,1,1,0,0,true); "
                 "gv_a=DialogLastCreated(); DialogDestroy(gv_a); gv_a=c_invalidDialogId; }")
assert not shadowed["errors"] and "gv_a" not in isolated_windows(shadowed["widgets"], [])

for axis,drop,between,expected in [
    ("i","i","",True), ("1","1","",True), ("i","j","",False),
    ("i","i","i+=1;",False), ("i","i","Wait(0.0,1);",False),
    ("Next()","Next()","",False), ("i","i","DialogDestroy(gv_slots[j]);",False),
]:
    src=f"""int[4] gv_slots;
    void Make(int i,int j){{
        DialogCreate(1,1,1,0,0,true); gv_slots[i]=DialogLastCreated();
        DialogDestroy(gv_slots[{drop}]); {between} gv_slots[{axis}]=c_invalidDialogId;
    }}"""
    tree=index(src)
    assert not tree["errors"]
    found=isolated_windows(tree["widgets"],[])
    assert ("gv_slots[]" in found)==expected,(axis,drop,between,found)
print("PASS indexed retirement requires a matching adjacent slot with stable axes")
