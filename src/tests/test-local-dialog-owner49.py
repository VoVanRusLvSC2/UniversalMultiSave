"""A newly observed child establishes a live parent even for a local dialog."""
import quickjs

from ums_scenario.templates import galaxy
from widget_vm48 import install


vm = quickjs.Context()
for module in ("WidgetIdentity", "WidgetSlot", "ObservedWidget"):
    install(vm, galaxy(module))
vm.eval("""
const state=new Map(), IntToString=String;
function DataTableValueExists(_,k){return state.has(k)}
function DataTableSetInt(_,k,v){state.set(k,v)}
function DataTableGetInt(_,k){return state.get(k)||0}
function DataTableSetBool(_,k,v){state.set(k,v)}
function DataTableGetBool(_,k){return !!state.get(k)}
function DialogControlGetDialog(id){return parent}
function DialogDestroy(id){}
const bank=new Map();
function UMS_SaveBool(k,v){bank.set(k,v)}
function UMS_LoadBool(k){return bank.get(k)}
let enabled=true, visits=0;
function UMSL_Widget(key,id,owner,control,save){
    if(id!==23 || owner!==parent || !control)throw Error("wrong widget");
    visits++;
    if(save){UMS_SaveBool(key+"UILive",true);UMS_SaveBool(key+"enabled",enabled)}
    else enabled=UMS_LoadBool(key+"enabled");
}
let parent=17;
// No global DialogLastCreated assignment, so the first observed handle is a child.
for(let round=0;round<100;round++){
    const slot="child"+round;
    UMSL47_Claim(slot,true,UMSL47_RegisterControl(23));
    if(!UMSL48_OwnsChild(slot,23,parent))throw Error("local child omitted");
    if(UMSL48_OwnsChild(slot,23,18))throw Error("wrong parent");
    for(let n=0;n<round;n++)
        if(UMSL47_Owns("child"+n,true,23))throw Error("stale claim after reuse");
    const initial=round%2===0;
    enabled=initial;
    UMSL47_Widget(slot,23,true,true);
    enabled=!initial;
    UMSL47_Widget(slot,23,true,false);
    if(enabled!==initial || !bank.get(slot+"UILive"))throw Error("lost snapshot");
    enabled=!initial;
    UMSL47_DialogDestroy(parent);
    UMSL47_Widget("dead",23,true,true);
    if(visits!==2*(round+1)||bank.get("deadUILive")!==false)throw Error("retired access");
    if(UMSL47_Owns(slot,true,23))throw Error("child survived destruction");
}
parent=0;
UMSL47_RegisterControl(24);
if(state.has("UMS47.D.0")||UMSL47_ImageLive(24))throw Error("invalid parent");
""")
print("PASS local dialog child capture and parent generation reuse x100")
