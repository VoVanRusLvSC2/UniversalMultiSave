"""Execute generated reset against changed seats and repeated rollbacks."""
import re
import quickjs
from ums_scenario.templates import galaxy
from ums_scenario.frontend.recovery_ast import verify_worker

helper=galaxy("StagedInheritance49")
verify_worker(helper)
ctx=quickjs.Context()
ctx.eval("""
let c_maxPlayers=4,c_triggerControlTypeLabel=3,c_invalidDialogControlId=0;
let saved=new Map(),table=new Set(),released=[],error="",kind=3,host=7;
function UMS_LoadInt(key){return saved.get(key)||0;}
function UMS_LoadBool(key){return !!saved.get(key);}
function UMS_GetMappedPlayer(p){return p==1?3:p==2?1:0;}
function DataTableValueExists(_,key){return table.has(key);}
function DataTableSetString(_,k,v){error=v;}
function DialogControlGetDialog(id){if(id<=0)throw Error();return host;}
function DialogControlGetType(id){return kind;}
const IntToString=String;
function UMS_RegisterControl(key,id){if(id!=0)throw Error();}
function UMSL47_ForgetControl(id){table.clear();}
function DialogControlDestroy(id){released.push(id);}
function reset(key,id,parent){"""+re.sub(r"(?m)^    (string|bool|int) ","    let ",helper.split("{",1)[1]))
ctx.eval("""
saved.set("kChild",2);saved.set("ku1Type",4);saved.set("ku2Type",4);
for(let n=0;n<100;n++){
 const id=n+1, marker="UMS.ui."+id+".3";
 if(reset("k",id,7)!==id)throw Error("unnecessary replacement");
 table.add(marker+"Prop256");saved.set("ku1Prop",256);
 if(reset("k",id,7)!==id)throw Error("known style");
 saved.set("ku1Prop",0);
 if(reset("k",id,7)!==0||released.length!==n+1)throw Error("inherited style");
 if(reset("k",0,7)!==0||released.length!==n+1)throw Error("duplicate release");
}
table.add("UMS.ui.101.1C");saved.set("ku2HasC",true);
if(reset("k",101,7)!==101)throw Error("known tint");
saved.set("ku2HasC",false);
if(reset("k",101,7)!==0)throw Error("future tint");
if(reset("k",102,8)!==102||error===""||released.length!==101)throw Error("foreign owner");
""")
print("PASS inherited stock label x100, remapped seats, style and tint")
