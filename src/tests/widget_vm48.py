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
    if "bool UMSF49_SeatRecord(" in text:
        # Distinct fake SDK types for typed input journals.
        vm.eval("globalThis.c_triggerControlTypeListBox ??= 51; globalThis.c_triggerControlTypePulldown ??= 52; globalThis.c_triggerControlTypeEditBox ??= 53;")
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


def install_dialog_registry(vm, *, builder=False):
    """Supply the part of the mod's window bank used by generated preflight."""
    from ums_scenario.templates import galaxy

    graph = galaxy("WindowGraph49")
    install(vm, graph[:graph.index("int UMSF49_ResolveWindow")])
    if builder:
        install(vm,galaxy("BuilderSurface50"))
    vm.eval("const builderRegistry="+str(builder).lower()+";")
    vm.eval("""
function libA55E0401_gf_GuiGet(k){
    if(builderRegistry && k.startsWith("B") && bank.has(k.slice(1)))return bank.get(k.slice(1))?"1":"0";
    return bank.get(k)||"";
}
const libA55E0401_gv_ums_src=1,libA55E0401_gv_ums_sec="test";
function UMSX_BankKeyExists(src,section,key){
    if(src!==1 || section!=="test")return false;
    if(builderRegistry && !key.startsWith("NameUIdialog_"))return bank.has(key.replace(/^(NameT|[SCIBF])/,""));
    return bank.has(key.startsWith("B") ? key.slice(1) : key);
}
function captureWindows(){
    // The mod writes the dialog registry separately from UMS_AutoSave.
    for(const [field,live] of bank) if(field.endsWith("Live") && live){
        const id=field.slice(0,-4);
        bank.set("dialog_"+id,"1 0 400 300 2 0 0 1.0 0 1 1 1 0 1");
        bank.set("NameUIdialog_"+id,"");
        bank.set("imgdialog_"+id,"");
        bank.set("layoutdialog_"+id,"0 absolute");
    }
}
const StringLength=s=>s.length, StringSub=(s,a,b)=>s.slice(a-1,b), StringFind=(s,v)=>s.indexOf(v)+1;
function StringWord(s,i){return s.split(" ")[i-1]||""}
function StringToInt(s){return Number(s)}
""")


def install_meter_range(vm):
    """Use the exact preflight function shared by archived and current controls."""
    from ums_scenario.templates import galaxy
    module = galaxy("GraphControl49")
    start = module.index("bool UMSF50_MeterRange(")
    install(vm, module[start:module.index("\n}",start)+2])


def history_vm():
    """Host doubles shared by scalar and indexed generation journals."""
    vm=quickjs.Context()
    vm.eval("""
let table={},bank={},live=new Map(),buttons=new Map(),seq=0,error='';
const IntToString=String,c_invalidDialogId=-1,c_triggerControlTypeButton=6,c_triggerControlTypeProgressBar=8;
function DataTableValueExists(_,k){return k in table}
function DataTableValueRemove(_,k){delete table[k]}
function DataTableGetInt(_,k){return table[k]||0}
function DataTableGetString(_,k){return table[k]||''}
function DataTableSetInt(_,k,v){table[k]=v}
function DataTableSetString(_,k,v){table[k]=v;if(k==='UMS.Block'||k==='UMS.VerifyError')error=v}
function UMS_SaveInt(k,v){bank[k]=v}
function UMS_SaveString(k,v){bank[k]=v}
function UMS_SaveBool(k,v){bank[k]=v}
function UMS_LoadInt(k){return bank[k]||0}
function UMS_LoadString(k){return bank[k]||''}
function UMS_LoadBool(k){return !!bank[k]}
function UMS_RegisterDialog(k,v){table['dialog.'+k]=v}
function UMS_RegisterControl(k,v){UMSX_Key(k,0,v)}
function UMSX_Key(k,_,v){if(v)table['UMS.key.'+k]=v;else delete table['UMS.key.'+k]}
function UMSF49_WindowRecord(k){return !!bank[k+'Live']}
function UMSF49_FixedSurface(k,id,before){return before||live.has(id)}
function UMSF49_VerifyWindow(k,id){return table['dialog.'+k]===id}
function DialogControlGetDialog(id){return buttons.get(id)?.parent}
function DialogControlGetType(id){return buttons.get(id)?.kind}
function UMSX_StockPosition47(id){if(!buttons.has(id))throw Error('missing child')}
function UMSX_Control(k,id,save){
  if(save)bank[k]=buttons.get(id).text;
  else buttons.get(id).text=bank[k]
}
function UMSX_CheckStock47(k,id){if(bank[k+'Raw48']!==buttons.get(id).kind+2||buttons.get(id).text!==bank[k])throw Error('lost text')}
function UMSF49_SeatRecord(k,id,parent,kind,before){
    return k in bank && (before||buttons.get(id).parent===parent&&buttons.get(id).kind===kind)
}
""")
    install_meter_range(vm)
    return vm
