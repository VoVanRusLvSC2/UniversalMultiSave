"""Run the actual appearance restore with different control IDs and player mappings."""
from pathlib import Path
import re
import quickjs
from ums_scenario.frontend.recovery_ast import verify_worker

from tracked_source import tracked_source
tracked = tracked_source()
code = re.search(r"^void UMSX_Appearance\(.*?^}",tracked,re.M|re.S)[0]
verify_worker(code)
body = code[code.index("{"):].replace("string ", "let ")
vm = quickjs.Context()
vm.eval("""
let table=new Map(),bank=new Map(),live=new Map(),standard=true,kind=1,uxUnknown=0;
let c_triggerControlTypeButton=1,c_triggerControlTypeImage=2,c_triggerControlPropertyColor=6;
let c_triggerControlPropertyImage=7,c_triggerControlPropertyTooltip=8;
const IntToString=String;
function DataTableValueExists(_,k){return table.has(k)}
function DataTableGetColor(_,k){return table.get(k)}
function DataTableGetBool(_,k){return table.get(k)}
function DataTableValueRemove(_,k){table.delete(k)}
function UMSX_Properties(){}
function DialogControlGetType(){return kind}
function UMSX_StandardControl(){return standard}
function UMS_SaveInt(k,v){bank.set(k,v)}
function UMS_LoadInt(k){return bank.get(k)||0}
const UMS_SaveBool=UMS_SaveInt, UMS_LoadBool=UMS_LoadInt;
const UMS_SaveColor=UMS_SaveInt, UMS_LoadColor=UMS_LoadInt;
function ColorWithAlpha(r,g,b,a){return [r,g,b,a].join(",")}
function UMSX_DialogControlSetPropertyAsColor(id,prop,p,v){
    if(prop!==6)throw Error("wrong color property");
    table.set("UMS.ui."+id+"."+p+"C",v);
    live.set(id+"."+p,v)
}
function UMSX_libNtve_gf_SetDialogItemDesaturated(id,v,p){
    table.set("UMS.ui."+id+"."+p+"Gray",v);
    live.set(id+"."+p+"Gray",v)
}
function appearance(k,id,p,pg,save)"""+body+"""
for(kind of [1,2]){
    table.clear();live.clear();bank.clear();
    const neutral="100,100,100,100", chosen="58,58,11,100", clear="0,0,0,0";
    function tint(id,p,c){UMSX_DialogControlSetPropertyAsColor(id,6,p,c)}
    tint(1,1,chosen);tint(2,2,clear);
    UMSX_libNtve_gf_SetDialogItemDesaturated(2,true,1);
    appearance("first",1,1,1,true);
    appearance("second",2,1,1,true);
    appearance("other",2,2,2,true);
    for(let i=0;i<100;i++){
        tint(11,3,neutral);tint(12,3,chosen);tint(12,2,chosen);
        UMSX_libNtve_gf_SetDialogItemDesaturated(12,false,3);
        appearance("first",11,3,3,false);
        appearance("second",12,3,3,false);
        if(live.get("11.3")!==chosen || live.get("12.3")!==neutral)throw Error("future tint survived");
        if(table.has("UMS.ui.12.3C"))throw Error("neutral became an explicit override");
        if(!live.get("12.3Gray") || live.get("12.2")!==chosen)throw Error("player or gray state");
        appearance("other",12,2,2,false);
        if(live.get("12.2")!==clear)throw Error("transparent color lost");
    }
    standard=false;tint(13,3,chosen);
    appearance("second",13,3,3,false);
    if(live.get("13.3")!==chosen)throw Error("inherited XML tint overwritten");
    standard=true;
}
""")
print("PASS two-control tint rollback with remapped players, explicit zero alpha and inherited XML color x100")
