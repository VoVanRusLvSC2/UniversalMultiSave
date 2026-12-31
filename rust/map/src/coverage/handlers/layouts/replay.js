const c_triggerControlTypePanel=6,c_triggerControlTypeLabel=7,c_invalidDialogControlId=-1;
const hud={panel:21,title:22}, kinds={21:6,22:7}, data={}, bank={}, labels={};
let next=23, locale="A";
const IntToString=String;
const DialogControlGetType=id=>kinds[id];
const DataTableSetString=(_,key,value)=>data[key]=value;
const DataTableGetString=(_,key)=>data[key];
const DataTableValueRemove=(_,key)=>delete data[key];
const DataTableValueExists=(_,key)=>Object.hasOwn(data,key);
const UMS_SaveInt=(key,n)=>bank["I"+key]=n;
const UMS_LoadInt=key=>bank["I"+key]||0;
const UMS_SaveBool=(key,b)=>bank["B"+key]=b?"1":"0";
const UMS_LoadBool=key=>bank["B"+key]==="1";
const libA55E0401_gf_GuiGet=key=>bank[key]||"";
const PlayerGroupAll=()=>-1;
const StringExternal=key=>locale+"/"+key;
function libNtve_gf_SetDialogItemText(id,value,group){
    if(kinds[id]!==7 || group!==-1) throw Error("wrong label");
    labels[id]=value;
}
function UMSX_Control(key,id,save){
    if(!data["UMS.xml."+id]) throw Error("missing XML path at transfer");
}
function UMSX_DialogControlHookupStandard(kind,path){
    const id=next++;
    kinds[id]=kind;
    data["UMS.xml."+id]=path;
    return id;
}
function requireValue(ok){if(!ok) throw Error("layout replay");}
requireValue(savePanel()&&saveLabel());
requireValue(!Object.keys(data).length); // borrowed paths never become ownership
locale="B";
for(let i=0;i<100;i++){
    requireValue(checkPanel()&&checkLabel());
    requireValue(loadPanel()&&loadLabel()&&verifyPanel()&&verifyLabel());
    requireValue(next===25 && labels[hud.title]==="B/Param/Title");
    labels[hud.title]="mutated";
}
data["UMS.xml."+hud.title]="Other";
requireValue(!verifyLabel() && loadLabel() && verifyLabel() && next===26);
kinds[hud.title]=6;
requireValue(!verifyLabel());
kinds[hud.title]=7;
const hook=Object.keys(bank).find(k=>k.endsWith("Hook49") && bank[k]===9);
delete bank[hook];
requireValue(!checkLabel());
hud.title=-1;
requireValue(saveLabel()&&checkLabel());
hud.title=22;
requireValue(loadLabel()&&hud.title===-1&&verifyLabel());
true;
