from pathlib import Path
import re
import quickjs

def install_links(vm,code):
    # This fixture extracts the generated save / prepare bodies in isolation.
    # Include their actual link-pass dependencies too.
    src=code[code.index("int umsl47DialogEpoch;"):code.index("bool UMSL47_DialogSurface")]
    src=re.sub(r"^void (\w+)\(([^)]*)\)",lambda m:
               "function "+m[1]+"("+re.sub(r"\b(?:int|bool|string) ","",m[2])+")",src,flags=re.M)
    vm.eval(re.sub(r"^(\s*)(?:string|int|bool) ",r"\1let ",src,flags=re.M)+"\numsl47DialogEpoch=0;")
    if "void UMSF49_SaveEmptyWindow(" in code:
        install(vm,code[code.index("void UMSF49_SaveEmptyWindow("):code.index("bool UMSF49_WindowSurface(")])
        vm.eval("globalThis.c_invalidDialogId=-1;")

def install(vm,text):
    text=re.sub(r"^(?:bool|void|int|string) (\w+)\(([^)]*)\)",lambda m:
                "function "+m[1]+"("+re.sub(r"\b(?:int|bool|string) ","",m[2])+")",text,flags=re.M)
    vm.eval(re.sub(r"^(\s+)(?:string|int|bool) ",r"\1let ",text,flags=re.M))

def widget_vm(code):
    vm=quickjs.Context()
    install_links(vm,code)
    vm.eval("""
let gv_hud={lv_box:[0,0,0,0],lv_picture:[0,0,0,0]}, errors=[],grants=0;
let engine=new Set(),pictures=new Map(),seq=0,lastBox,lastPicture;
let table=new Map(),bank=new Map(),releases=0;
const Color=()=>1,StringToText=String,IntToString=String;
const c_anchorCenter=4,c_anchorTopLeft=0,c_triggerImageTypeNormal=1,c_triggerBlendModeNormal=0;
function DataTableValueExists(_,k){return table.has(k)}
function DataTableValueRemove(_,k){table.delete(k)}
function DataTableGetInt(_,k){return table.get(k)||0}
function DataTableGetBool(_,k){return !!table.get(k)}
function DataTableSetInt(_,k,v){table.set(k,v)}
function DataTableSetBool(_,k,v){table.set(k,v)}
function DataTableSetString(_,k,v){errors.push([k,v])}
function DialogCreate(){lastBox=++seq;engine.add(lastBox);return lastBox}
function DialogLastCreated(){return lastBox}
function DialogControlLastCreated(){return lastPicture}
function DialogControlGetDialog(id){if(!pictures.has(id))throw Error("stale getter");return pictures.get(id)}
function libNtve_gf_CreateDialogItemImage(parent){
 if(!engine.has(parent))throw Error("missing parent");
 lastPicture=++seq;pictures.set(lastPicture,parent);return lastPicture
}
function DialogDestroy(id){
 if(!engine.delete(id))throw Error("double dialog release");
 for(let [c,d] of pictures)if(d===id)pictures.delete(c)
}
function DialogControlDestroy(id){if(!pictures.delete(id))throw Error("double control release");releases++}
const reverse=new Map();
function UMSX_Key(k,old,id){if(id)reverse.set(k,id);else reverse.delete(k)}
let samples=0;
function UMSX_StockPosition47(id){
 if(!pictures.has(id)||!engine.has(pictures.get(id)))throw Error("stale placement");
 if(![...reverse.values()].includes(id))throw Error("unbound placement");
 samples++;
}
function GrantReward(){grants++}
function UMSL47_ForgetControl(){}
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_SaveBool(k,v){bank.set(k,v)}
function UMS_SaveString(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
function UMS_LoadBool(k){return !!bank.get(k)}
function UMSL_Widget(k,id,parent,control,save){
 if(!engine.has(parent)||(control&&pictures.get(id)!==parent))throw Error("stale payload");
 if(save)UMS_SaveBool(k+"UILive",true)
}
""")
    return vm


def install_layout(vm):
    """Load the real alias registry and layout writer into a UI simulation."""
    registry = (Path(__file__).resolve().parents[1] / "mod/tracked/Subscriptions.galaxy").read_text("utf-8-sig")
    install(vm, registry[registry.index("void UMSX_Key("):registry.index("\n}", registry.index("void UMSX_Layout("))+2]
            .replace("playergroup pg=", "int pg="))


def install_slot_checks(vm):
    """Ownership fixtures have no active player seats. Run real slot guards."""
    from ums_scenario.templates import galaxy
    install(vm, galaxy("GraphControl49").replace("string issue;", 'string issue="";'))
    vm.eval("const c_maxPlayers=3,c_triggerControlTypeProgressBar=9;")
