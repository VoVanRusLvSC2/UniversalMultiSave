"""Run emitted Galaxy allocation, saved layout and sibling checks in QuickJS."""
from pathlib import Path
from ums_scenario.parser.lexer import tokens, pairs
from widget_vm48 import widget_vm, install, install_layout
from ums_scenario.presentation import binding_key


def exercise(code, report):
    groups = [line.split("\t")[2:] for line in report.splitlines() if line.startswith("LayoutGroup50\t")]
    vm = widget_vm("int umsl47DialogEpoch;\nbool UMSL47_DialogSurface")
    install_layout(vm)
    layout = Path("mod/tracked/ControlProperties.galaxy").read_text("utf-8-sig")
    vm.eval("let uxLayoutCount=0,uxLayoutPending=false,uxLayoutNames=[],uxLayoutIds=[],uxLayoutPlayers=[];")
    install(vm,layout[layout.index("void UMSX_DrainLayout("):layout.index("// Property 4")])
    for symbol in ("UMSF48_LiveOwner","UMSF48_SaveRaw","UMSF48_CheckRaw","UMSF48_PrepareRaw",
                   "UMS_AutoRefresh","UMS_AutoSave","UMS_AutoPrepareFields","UMSF49_CheckSibling"):
        start = code.rfind("\n",0,code.index(" "+symbol+"("))+1
        block = list(tokens(code[start:]))
        opening = next(i for i,t in enumerate(block) if t.text=="{")
        install(vm,code[start:start+block[pairs(block)[opening]].end])
    vm.eval("""
let gv_info={},gv_window=40,gt_Page=1,uxUnknown=0,uxSkipped=0;
const c_triggerControlTypeImage=3,c_invalidDialogControlId=0,c_maxPlayers=3;
const PlayerGroupSingle=p=>p,StringToInt=Number,StringWord=(s,i)=>s.split(" ")[i-1];
const TriggerGetFunction=()=>"Build", links=new Map(),placed=new Map();
function UMS_RegisterTrigger(){}
function UMS_RegisterDialog(){}
function UMS_RegisterControl(key,id){UMSX_Key(key,0,id)}
function UMSX_LayoutKey(id,p){return "layout."+id+"."+p}
function UMS_LoadString(k){return bank.get(k)||""}
function DataTableGetString(_,k){return table.get(k)||""}
function DataTableSetString(_,k,v){table.set(k,v)}
function DialogControlGetType(id){if(!pictures.has(id))throw Error("dead handle");return 3}
function UMSX_DialogControlCreate(panel,type){
 if(panel!==gv_window||type!==3)throw Error("wrong factory");
 pictures.set(++seq,panel);return seq;
}
function UMSX_DialogControlSetPositionRelative(id,p,a,host,r,x,y){
 if(y!==3-p)throw Error("swapped seat");
 placed.set(id+"."+p,host);
}
function UMSX_StockPosition47(id){
 if(!links.has(id))return;
 for(let p=1;p<3;p++){
    let k=UMSX_LayoutKey(id,p);
    table.set(k,"1 2 0 "+p);
    table.set(k+"P",links.get(id));
 }
}
function UMSX_Control(key,id,save){
 if(save)bank.set(key+"Seats48",6);
 for(let p=1;p<3;p++){
    if(save && links.has(id))UMSX_Layout(key+'u'+p,id,p,true);
    if(!save && bank.has(key+'u'+p+'rel'))UMSX_DeferLayout(key+'u'+p,id,3-p);
 }
}
""")
    clear, populate, check = [], [], []
    for host,names in groups:
        for field in [*names.split(","),host]:
            if "." not in field:
                vm.eval(f"let {field};")
            vm.eval(f"{field}=UMSX_DialogControlCreate(gv_window,3)")
            clear.append(f"{field}=0;")
        for field in names.split(","):
            key = binding_key(field,"Control")
            stamp = binding_key(host,"Control")
            populate.append(f"links.set({field},{host});")
            check.append(f"""
if(!UMSF49_CheckSibling("{key}","{stamp}",{host},false,true))throw Error("missing peer");
for(let p=1;p<3;p++)if(placed.get({field}+"."+p)!=={host})throw Error("stale anchor");
if(UMSF49_CheckSibling("{key}","{stamp}",{host}+1,false,true))throw Error("foreign id");
bank.set("{key}u2rel","other");
if(UMSF49_CheckSibling("{key}","{stamp}",0,true,true))throw Error("damaged seat");
bank.set("{key}u2rel","{stamp}");
""")
    vm.eval("""
for(let i=0;i<100;i++){
 links.clear();
 """+"".join(populate)+"""
 UMS_AutoRefresh();UMS_AutoSave();
 const start=seq;
 gv_window++;pictures.clear();table.clear();placed.clear();
 """+"".join(clear)+"""
 UMS_AutoRefresh();UMSX_BeginLayout();UMS_AutoPrepareFields();UMS_AutoPrepareFields();
 if(placed.size)throw Error("early placement");
 UMSX_EndLayout();
 if(uxLayoutCount||seq!==start+6||placed.size!==8||uxUnknown||uxSkipped)throw Error("duplicate or missing");
 """+"".join(check)+"""
}
""")
