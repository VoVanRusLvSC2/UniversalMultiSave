"""Per-seat hover artwork travels through the production string journal."""
import re
import quickjs

from tracked_source import tracked_source
from ums_scenario.frontend.recovery_ast import verify_worker


runtime = tracked_source()
vm = quickjs.Context()
for i, prop in enumerate(sorted(set(re.findall(r"c_triggerControlProperty\w+",runtime)))):
    vm.eval(f"const {prop}={i};")

for name in ("UMSX_ObserveString", "UMSX_DialogControlSetPropertyAsString", "UMSX_Properties"):
    body = re.search(r"^void "+name+r"\(.*?^}",runtime,re.S|re.M)[0]
    verify_worker(body)
    body = re.sub(r"^void (\w+)\(([^)]*)\)", lambda m:"function "+name+"("+
                  ",".join(param.split()[-1] for param in m[2].split(","))+")",body)
    vm.eval(re.sub(r"^( +)(?:string|int|bool|fixed) ",r"\1let ",body,flags=re.M))

vm.eval("""
let journal={},bank={},images={},xml=false,error="",writes=0;
const c_triggerControlTypeButton=5,c_triggerControlTypeEditBox=6,c_triggerControlTypeSlider=101,c_triggerControlTypeProgressBar=102,c_triggerControlTypeImage=7;
const c_maxPlayers=3,c_playerTypeUser=1,c_playerStatusActive=1,IntToString=String;
const libA55E0401_gv_ums_src=0,libA55E0401_gv_ums_sec=0;
const DialogControlGetType=()=>5,UMSX_StandardControl=()=>!xml;
const PlayerType=()=>1,PlayerStatus=()=>1,PlayerGroupHasPlayer=(g,p)=>g===p;
const DataTableValueExists=(_,k)=>k in journal,DataTableValueRemove=(_,k)=>delete journal[k];
const DataTableGetInt=(_,k)=>journal[k],DataTableGetString=DataTableGetInt;
const DataTableSetInt=(_,k,v)=>journal[k]=v;
function DataTableSetString(_,k,v){if(k==="UMS.VerifyError")error=v;else journal[k]=v}
const UMS_SaveInt=(k,v)=>bank[k]=v,UMS_SaveString=UMS_SaveInt;
const UMS_LoadInt=k=>bank[k]??0,UMS_LoadString=k=>bank[k]??"";
const UMSX_BankKeyExists=(b,s,k)=>k.substring(1) in bank;
const hover=c_triggerControlPropertyHoverImage;
function DialogControlSetPropertyAsString(id,prop,p,v){
 if(prop!==hover)throw Error("unexpected property");
 writes++;images[id+"."+p]=v;
}
function write(id,p,v){UMSX_DialogControlSetPropertyAsString(id,hover,p,v)}
function io(id,p,slot,save){UMSX_Properties("K"+slot,"UMS.ui."+id+"."+p,id,p,p,save)}
for(let i=0;i<100;i++){
 bank={};journal={};images={};xml=false;error="";
 const saved=i%2?"Assets/Selected.dds":"";
 write(1,1,saved);io(1,1,1,true);io(1,2,2,true);
 write(1,2,"Discarded");io(1,2,2,false);
 if(images["1.2"]!=="" || (journal["UMS.ui.1.2Prop"]&512) || "UMS.ui.1.2Prop512" in journal)
   throw Error("future hover override survived");
 const count=writes;io(1,2,2,false);
 if(writes!==count)throw Error("duplicate reset");
 write(7,2,"Other");io(7,2,1,false);
 if(error || images["7.2"]!==saved || !(journal["UMS.ui.7.2Prop"]&512))throw Error("wrong seat");
 write(7,1,"Template");xml=true;io(7,1,2,false);
 if(images["7.1"]!=="Template")throw Error("inherited template cleared");
 xml=false;delete bank.K1Prop512;write(7,2,"Untouched");io(7,2,1,false);
 if(!error.includes("Missing hover") || images["7.2"]!=="Untouched")throw Error("missing artwork accepted");
}
""")
print("PASS hover image x100, empty, absent, remapped player, template and damaged record")

from ums_scenario.fields import generate
from ums_scenario.presentation import observed_calls

source = """int gv_window;
int[9] gv_item;
void Setup(){
    DialogCreate(200,20,c_anchorCenter,0,0,false);
    gv_window=DialogLastCreated();
}
void Build(int i){
    @create
    gv_item[i]=DialogControlLastCreated();
    DialogControlFadeTransparency(DialogControlLastCreated(),PlayerGroupAll(),0.0,100.0);
    DialogControlSetFullDialog(DialogControlLastCreated(),PlayerGroupAll(),true);
}
"""
for kind, args in [("Button",'StringToText("Buy"),NextArt()'),
                   ("Image",'NextArt(),c_triggerImageTypeNormal,false,Color(100,100,100),c_triggerBlendModeNormal')]:
    call = f'libNtve_gf_CreateDialogItem{kind}(gv_window,100,30,c_anchorCenter,0,0,StringToText(""),{args});'
    assert observed_calls(call) == "UMSX_"+call
    program = source.replace("@create", call)
    code, report = generate(program, [], [], expanded=True)
    assert "NextArt" not in code and "SplitChild48" in report and "LiveControl48" in report
    assert "c_triggerControlType"+kind in report
    for bad in (program.replace("0.0,100.0","Capture(DialogControlLastCreated()),100.0"),
                program.replace("0.0,100.0","0.0,100.0);i=DialogControlLastCreated("),
                program.replace("PlayerGroupAll()", "UnknownGroup()")):
        _, report = generate(bad, [], [], expanded=True)
        assert "LiveControl48" not in report
print("PASS dynamic button and image artwork only evaluated during original creation, escape rejected")
